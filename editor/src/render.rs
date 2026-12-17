//! Render into a multisampled offscreen target, then let egui composite its UI.
use crate::{
    mesh::{self, Vertex, COUNT},
    world::{Instance, View, World, BACKGROUND},
};
use eframe::{egui, egui_wgpu::RenderState};
use wgpu::{util::DeviceExt, *};

const SOURCE: &str = concat!(
    include_str!("../shaders/scene.wgsl"),
    "\n",
    include_str!("../shaders/vertex.wgsl"),
    "\n",
    include_str!("../shaders/fragment.wgsl")
);
const COLOR: TextureFormat = TextureFormat::Rgba8Unorm;
const DEPTH: TextureFormat = TextureFormat::Depth32Float;
const SAMPLES: u32 = 4;

struct Targets {
    size: [u32; 2],
    color: TextureView,
    msaa: TextureView,
    depth: TextureView,
    handle: egui::TextureId,
}

impl Targets {
    fn new(rs: &RenderState, size: [u32; 2], prev: Option<egui::TextureId>) -> Self {
        let texture = |label, format, samples| {
            let mut usage = TextureUsages::RENDER_ATTACHMENT;
            if samples == 1 {
                usage |= TextureUsages::TEXTURE_BINDING;
            }
            rs.device
                .create_texture(&TextureDescriptor {
                    label: Some(label),
                    dimension: TextureDimension::D2,
                    format,
                    size: Extent3d {
                        width: size[0],
                        height: size[1],
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: samples,
                    usage,
                    view_formats: &[],
                })
                .create_view(&TextureViewDescriptor::default())
        };
        let color = texture("Viewport", COLOR, 1);
        let handle = if let Some(id) = prev {
            rs.renderer.write().update_egui_texture_from_wgpu_texture(
                &rs.device,
                &color,
                FilterMode::Linear,
                id,
            );
            id
        } else {
            rs.renderer
                .write()
                .register_native_texture(&rs.device, &color, FilterMode::Linear)
        };
        Self {
            size,
            color,
            handle,
            msaa: texture("MSAA", COLOR, SAMPLES),
            depth: texture("Depth", DEPTH, SAMPLES),
        }
    }
}

pub struct Renderer {
    rs: RenderState,
    pub meshes: [Vec<Vertex>; COUNT],
    geometry: [Buffer; COUNT],
    view: Buffer,
    group: BindGroup,
    pipeline: RenderPipeline,
    instances: Buffer,
    targets: Option<Targets>,
}

fn instance_buffer(device: &Device, size: u64) -> Buffer {
    device.create_buffer(&BufferDescriptor {
        label: Some("Instances"),
        size,
        usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

impl Renderer {
    pub fn new(rs: RenderState) -> Self {
        let device = &rs.device;
        let meshes = mesh::meshes();
        let geometry = std::array::from_fn(|i| {
            device.create_buffer_init(&util::BufferInitDescriptor {
                label: Some("Unit mesh"),
                contents: bytemuck::cast_slice(&meshes[i]),
                usage: BufferUsages::VERTEX,
            })
        });
        let view = device.create_buffer(&BufferDescriptor {
            label: Some("View"),
            size: std::mem::size_of::<View>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let shader = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("Scene WGSL"),
            source: ShaderSource::Wgsl(SOURCE.into()),
        });
        let pipeline=device.create_render_pipeline(&RenderPipelineDescriptor{
            label:Some("Instanced scene"),layout:None,
            vertex:VertexState{
                module:&shader,entry_point:Some("vs_main"),compilation_options:Default::default(),
                buffers:&[
                    VertexBufferLayout{
                        array_stride:std::mem::size_of::<Vertex>() as u64, step_mode:VertexStepMode::Vertex,
                        attributes:&vertex_attr_array![0=>Float32x3,1=>Float32x3]
                    },
                    VertexBufferLayout{
                        array_stride:std::mem::size_of::<Instance>() as u64,step_mode:VertexStepMode::Instance,
                        attributes:&vertex_attr_array![2=>Float32x4,3=>Float32x4,4=>Float32x4,5=>Float32x4,6=>Float32x4,7=>Float32x4]
                    }
                ]
            },
            primitive:PrimitiveState::default(),
            depth_stencil:Some(DepthStencilState{
                format:DEPTH,depth_write_enabled:true,depth_compare:CompareFunction::Less,
                stencil:Default::default(),bias:Default::default()
            }),
            multisample:MultisampleState{count:SAMPLES,..Default::default()},
            fragment:Some(FragmentState{
                module:&shader,entry_point:Some("fs_main"),compilation_options:Default::default(),
                targets:&[Some(ColorTargetState{format:COLOR,blend:None,write_mask:ColorWrites::ALL})]
            }),
            multiview:None,cache:None
        });
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("Camera and lights"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[BindGroupEntry {
                binding: 0,
                resource: view.as_entire_binding(),
            }],
        });
        let instances = instance_buffer(device, 4096);
        Self {
            rs,
            meshes,
            geometry,
            view,
            group,
            pipeline,
            instances,
            targets: None,
        }
    }

    pub fn draw(&mut self, world: &World, pixels: egui::Vec2) -> egui::TextureId {
        let rs = &self.rs;
        let max = rs.device.limits().max_texture_dimension_2d.min(4096) as f32;
        let scale = (max / pixels.max_elem()).min(1.0);
        let size = [pixels.x, pixels.y].map(|s| (s * scale).round().max(1.0) as u32);
        if self.targets.as_ref().map(|t| t.size) != Some(size) {
            self.targets = Some(Targets::new(
                rs,
                size,
                self.targets.as_ref().map(|t| t.handle),
            ));
        }
        let targets = self.targets.as_ref().unwrap();
        let data: Vec<_> = world.batches.iter().flatten().copied().collect();
        let bytes = bytemuck::cast_slice(&data);
        if bytes.len() as u64 > self.instances.size() {
            self.instances = instance_buffer(&rs.device, bytes.len().next_power_of_two() as u64);
        }
        if !bytes.is_empty() {
            rs.queue.write_buffer(&self.instances, 0, bytes);
        }
        rs.queue
            .write_buffer(&self.view, 0, bytemuck::bytes_of(&world.view));
        let mut encoder = rs.device.create_command_encoder(&CommandEncoderDescriptor {
            label: Some("3D viewport"),
        });
        {
            let [r, g, b] = BACKGROUND.map(|v| ((v as f64 + 0.055) / 1.055).powf(2.4));
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("Scene"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &targets.msaa,
                    resolve_target: Some(&targets.color),
                    ops: Operations {
                        load: LoadOp::Clear(Color { r, g, b, a: 1. }),
                        store: StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: &targets.depth,
                    stencil_ops: None,
                    depth_ops: Some(Operations {
                        load: LoadOp::Clear(1.),
                        store: StoreOp::Discard,
                    }),
                }),
                occlusion_query_set: None,
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.group, &[]);
            pass.set_vertex_buffer(1, self.instances.slice(..));
            let mut first = 0;
            for (i, batch) in world.batches.iter().enumerate() {
                if batch.is_empty() {
                    continue;
                }
                let last = first + batch.len() as u32;
                pass.set_vertex_buffer(0, self.geometry[i].slice(..));
                pass.draw(0..self.meshes[i].len() as u32, first..last);
                first = last;
            }
        }
        rs.queue.submit([encoder.finish()]);
        targets.handle
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn check_gpu_layout_and_wgsl() {
        assert_eq!(std::mem::size_of::<View>(), 352);
        assert_eq!(std::mem::size_of::<Instance>(), 96);
        assert_eq!(std::mem::size_of::<Vertex>(), 24);
        let module = naga::front::wgsl::parse_str(SOURCE)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(SOURCE)));
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap();
    }
}
