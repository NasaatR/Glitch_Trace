use glitchtrace::{
    controls,
    core::Box2,
    presets::{LabelContent, Preset},
    templates::{Context, Template},
};
fn context() -> Context {
    Context {
        bounds: Box2 {
            x0: 10.,
            y0: 20.,
            x1: 30.,
            y1: 40.,
        },
        index: 0,
        scale: [0.5; 2],
        origin: [5., -5.],
        canvas: [100, 100],
        velocity: Some([3., 4.]),
        frame: 25.,
        time: 1.,
        decimals: 0,
    }
}
#[test]
fn templates_format_all_variables_in_layer_units_and_keep_zero_values() {
    let t=Template::parse("#{index} x:{x} y:{y} c:{cx}/{cy} {width}x{height} a:{area:1}% v:{speed:2} {vx}/{vy} f:{frame} t:{time:3}").unwrap();
    assert!(t.needs_motion && t.needs_time);
    assert_eq!(
        t.format(&context()).unwrap(),
        "#1 x:30 y:30 c:50/50 40x40 a:4.0% v:5.00 3/4 f:25 t:1.000"
    );
    let mut c = context();
    c.index = 0;
    c.time = 0.;
    c.velocity = Some([0.; 2]);
    assert_eq!(
        Template::parse("{index} {time} {speed}")
            .unwrap()
            .format(&c)
            .unwrap(),
        "1 0.00 0"
    );
    c.velocity = None;
    assert_eq!(
        Template::parse("{speed} {vx}").unwrap().format(&c).unwrap(),
        "-- --"
    );
}
#[test]
fn templates_handle_unicode_escaped_braces_line_breaks_and_negative_zero() {
    assert_eq!(
        Template::parse("{{Метка}} {index}\n{vx:2}")
            .unwrap()
            .format(&Context {
                velocity: Some([-0.0001, 0.]),
                ..context()
            })
            .unwrap(),
        "{Метка} 1\n0.00"
    );
    for invalid in ["{bad}", "{x", "}", "{x:4}", "{x:y}", "{{x}", "{x{y}}", "\0"] {
        assert!(Template::parse(invalid).is_err(), "{invalid}");
    }
}
#[test]
fn template_source_and_expanded_output_have_independent_bounds() {
    assert!(Template::parse(&"x".repeat(4097)).is_err());
    assert_eq!(
        Template::parse(&"Я".repeat(4096))
            .unwrap()
            .format(&context())
            .unwrap()
            .chars()
            .count(),
        4096
    );
    let repeated = Template::parse(&"{time:3}".repeat(500)).unwrap();
    assert!(
        repeated
            .format(&Context {
                time: 123456789.,
                ..context()
            })
            .is_err()
    );
}
#[test]
fn every_content_mode_and_template_roundtrips_without_losing_legacy_entries() {
    for (index, mode) in LabelContent::ALL.into_iter().enumerate() {
        let p = Preset {
            label_content: mode,
            text_template: "Region {index}: {width} x {height}".into(),
            ..Preset::default()
        };
        let live = Preset::from_json(p.to_json().unwrap().as_bytes()).unwrap();
        assert_eq!(live.label_content, mode);
        assert_eq!(live.settings.label_mode, index);
        assert_eq!(live.text_template, p.text_template);
        assert_eq!(controls::values(&live), controls::values(&p));
        assert_eq!(LabelContent::from_index(index), Some(mode));
    }
    assert_eq!(LabelContent::Coordinates.index(), 0);
    assert_eq!(LabelContent::CustomText.index(), 1);
    assert!(LabelContent::from_index(12).is_none());
    let a = Preset::default();
    let mut b = a.clone();
    b.text_template = "Another {index}".into();
    assert!(!controls::same_values(&a, &b));
}
