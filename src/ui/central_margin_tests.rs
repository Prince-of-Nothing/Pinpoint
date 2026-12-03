use super::central_margin;

#[test]
fn phone_gutter_applies_to_every_screen_but_the_map() {
    assert_eq!(central_margin(true, false).left, 16);
    assert_eq!(central_margin(true, false).right, 16);
    assert_eq!(central_margin(true, true).left, 0);
    assert_eq!(central_margin(false, false).left, 0);
}
