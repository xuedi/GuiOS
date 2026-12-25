use std::rc::Rc;

use super::*;
use crate::settings::Settings;
use crate::web::tests::Example;

fn browser() -> (Browser, Example) {
    let web = Example::default();
    let shared: Rc<dyn Web> = Rc::new(web.clone());
    (Browser::new(&shared, &Activities::default()), web)
}

/// One frame with this input, in a window of 800x600 at scale 1.5.
fn frame(context: &egui::Context, browser: &mut Browser, events: Vec<egui::Event>) {
    let settings = Settings { scale: Some(1.5), ..Default::default() };
    let now = Now { settings: &settings, active: true, activated: false };
    let screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(800.0, 600.0)));
    let input = egui::RawInput { screen_rect, events, ..Default::default() };
    let mut output = context.run_ui(input, |ui| {
        egui::Area::new(egui::Id::unique("page")).fixed_pos(egui::Pos2::ZERO).show(ui, |ui| {
            ui.set_min_size(vec2(800.0, 600.0));
            browser.show(ui, &now);
        });
    });
    output.textures_delta.clear();
}

fn button(at: egui::Pos2, pressed: bool) -> egui::Event {
    let button = egui::PointerButton::Primary;
    egui::Event::PointerButton { pos: at, button, pressed, modifiers: Default::default() }
}

#[test]
fn typed_addresses_are_loaded_and_enter_is_not_for_the_page() {
    let (mut browser, web) = browser();
    let context = egui::Context::default();
    frame(&context, &mut browser, vec![]);
    frame(&context, &mut browser, vec![]);
    let (width, height, _) = browser.size.unwrap();
    assert!(width > 1000 && height > 700, "{width}x{height}");
    let at = egui::pos2(400.0, 15.0);
    for pressed in [true, false] {
        frame(&context, &mut browser, vec![egui::Event::PointerMoved(at), button(at, pressed)]);
    }
    assert!(browser.editing);
    let enter = egui::Event::Key {
        key: egui::Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    };
    frame(&context, &mut browser, vec![egui::Event::Text("servo.org".into()), enter]);
    assert_eq!(web.orders.borrow().last(), Some(&Order::Load("https://servo.org".into())));
    assert!(browser.loading && !browser.editing);
}

#[test]
fn clicks_and_the_wheel_reach_the_page_in_its_own_pixels() {
    let (mut browser, web) = browser();
    browser.go("about:test".into());
    let context = egui::Context::default();
    frame(&context, &mut browser, vec![]);
    frame(&context, &mut browser, vec![]);
    web.orders.borrow_mut().clear();
    // The page ends in the bottom right corner.
    let (width, height, _) = browser.size.unwrap();
    let at = egui::pos2(790.0, 590.0);
    let wheel = egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: vec2(0.0, -1.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Default::default(),
    };
    frame(&context, &mut browser, vec![egui::Event::PointerMoved(at)]);
    frame(&context, &mut browser, vec![button(at, true)]);
    frame(&context, &mut browser, vec![button(at, false)]);
    frame(&context, &mut browser, vec![wheel]);
    let (x, y) = (width as i32 - 15, height as i32 - 15);
    let expected =
        [Order::Move(x, y), Order::Press(x, y), Order::Release(x, y), Order::Scroll(x, y, -1.0)];
    assert_eq!(*web.orders.borrow(), expected);
}

#[test]
fn pictures_are_given_back_one_frame_later() {
    let (mut browser, web) = browser();
    for number in [1, 2, 3] {
        web.news.borrow_mut().push_back(News::Frame(number));
        assert!(browser.update(true));
    }
    assert!(!browser.update(true));
    assert_eq!(browser.picture, Some((1, 3)));
    assert_eq!(*web.orders.borrow(), [Order::Free(1)]);
    assert!(!browser.update(false));
    assert_eq!(web.orders.borrow().last(), Some(&Order::Visible(false)));
}

#[test]
fn a_crashed_page_can_be_loaded_again() {
    let (mut browser, web) = browser();
    browser.go("https://servo.org/".into());
    web.news.borrow_mut().extend([News::Title("A page with a rather long title".into())]);
    browser.update(true);
    assert_eq!(browser.short_title(), "A page with a rath..");
    *web.crashed.borrow_mut() = true;
    assert!(browser.update(true));
    assert!(browser.page.is_err() && !browser.loading);
    let address = browser.address.clone();
    browser.go(address);
    assert!(browser.page.is_ok());
    assert_eq!(web.orders.borrow().last(), Some(&Order::Load("https://servo.org/".into())));
}

#[test]
fn a_page_does_not_change_what_is_being_typed() {
    let (mut browser, _) = browser();
    browser.learn(News::Address("about:blank".into()));
    assert_eq!(browser.text, "");
    browser.editing = true;
    browser.text = "ser".into();
    browser.learn(News::Address("https://servo.org/".into()));
    assert_eq!((browser.text.as_str(), browser.address.as_str()), ("ser", "https://servo.org/"));
}
