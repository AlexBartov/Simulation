//! Document, playback and geometry shared by the desktop UI and its tests.
pub mod mesh;
pub mod project;
pub mod render;
pub mod scene;
pub mod world;

#[cfg(test)]
mod tests {
    use super::{project::*, scene::*};

    #[test]
    fn original_models_roundtrip() {
        for text in [BALL, SPRINGS, ML] {
            let objects = parse_model(text).unwrap();
            let saved = write_model(&objects).unwrap();
            assert_eq!(parse_model(&saved).unwrap(), objects);
        }
    }

    #[test]
    fn all_shapes_and_project_settings_roundtrip() {
        let mut project = Example::Comparison.open().unwrap();
        for shape in Shape::palette() {
            project.add(shape).unwrap();
        }
        project.camera.yaw += 0.412;
        project.repeat = true;
        project.objects[3].visible = false;
        let encoded = project.to_json().unwrap();
        assert_eq!(Project::from_json(&encoded).unwrap(), project);
        let model = write_model(&project.objects).unwrap();
        assert_eq!(write_model(&parse_model(&model).unwrap()).unwrap(), model);
    }

    #[test]
    fn invalid_models_do_not_create_dangling_links() {
        for text in [
            String::new(),
            BALL.replace("SPHERE", "???"),
            BALL.replace("|0.5\n", "|NaN\n"),
            SPRINGS.replace("|0.125|5", "|0.125|8"),
            SPRINGS.replace("|SPHERE|4", "|SPHERE|5"),
            "A|AXES|0".into(),
        ] {
            assert!(parse_model(&text).is_err(), "{text}");
        }
        let mut p = Example::Springs.open().unwrap();
        assert_eq!(p.objects[3].shape.target(), Some(5));
        p.remove(5);
        assert!(p.objects.iter().all(|obj| obj.shape.target() != Some(5)));
        p.validate().unwrap();
    }

    #[test]
    fn playback_uses_every_reference_and_prediction_sample() {
        let mut p = Example::Comparison.open().unwrap();
        let original = Table::from_csv(ML_CSV).unwrap();
        assert_eq!(p.time, 0.0);
        for (i, &t) in original.values("TIME").unwrap().iter().enumerate() {
            p.advance(t - p.time);
            let positions = p.positions();
            for (id, name) in [(1, "y_true"), (2, "y_pred")] {
                let expected = original.values(name).unwrap()[i] as f32;
                assert!((positions[&id].y - expected).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn time_is_independent_of_previous_frames() {
        let mut p = Example::Ball.open().unwrap();
        for fps in [25, 50, 100] {
            p.time = 0.0;
            for _ in 0..fps * 7 / 5 {
                p.advance(1.0 / fps as f64);
            }
            assert!((p.positions()[&1].y - 0.45487).abs() < 0.00001);
        }
        p.time = 1.44;
        assert!((p.positions()[&1].y + 0.100376).abs() < 0.00001);
    }

    #[test]
    fn replacement_is_atomic_and_uses_names() {
        let mut p = Example::Comparison.open().unwrap();
        let original = p.clone();
        for csv in [
            "time,y\n1,0\n0,5",
            "t,z\n0,NaN",
            "t,z,Z\n1,1,1",
            "t,y",
            "t,y\n0",
        ] {
            assert!(p.import_csv(csv).is_err());
            assert_eq!(p, original);
        }
        assert_eq!(p.import_csv("Y_TRUE,t\n10,2\n30,6").unwrap(), 1);
        p.time = 4.0;
        assert_eq!(p.positions()[&1].y, 20.0);
        assert_eq!(p.positions()[&2].y, p.objects[2].position.y);
    }

    #[test]
    fn jumps_step_reverse_and_wrap() {
        let mut p = Example::Ball.open().unwrap();
        p.import_csv("time,y\n2,1\n3,2\n3,5\n6,4").unwrap();
        p.step(true);
        assert_eq!(p.positions()[&1].y, 5.0);
        p.step(false);
        assert_eq!(p.time, 2.0);
        p.speed = -1.0;
        p.repeat = true;
        assert!(p.advance(0.25));
        assert_eq!(p.time, 5.75);
        p.repeat = false;
        assert!(!p.advance(10.0));
        assert_eq!(p.time, 2.0);
        p.import_csv("time,y\n2,10").unwrap();
        assert!(!p.advance(1.0));
    }
}
