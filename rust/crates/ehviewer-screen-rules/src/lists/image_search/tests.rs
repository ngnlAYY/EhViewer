use super::{Action, Effect, State, View};

const IMAGE: &str = "content://media/picker/0/photopicker/media/42";

fn picked(image: Option<&str>) -> Action {
    Action::ImagePicked(image.map(str::to_owned))
}

fn showing(image: Option<&str>) -> View {
    View {
        image: image.map(str::to_owned),
    }
}

#[test]
fn a_new_screen_has_no_image_and_a_search_asks_for_one() {
    let mut state = State::new();
    assert_eq!(state.view(), showing(None));
    assert_eq!(
        state.update(Action::Search),
        vec![Effect::ShowSelectImageFirst]
    );
    assert_eq!(state, State::new());
}

#[test]
fn the_select_button_opens_the_picker_and_keeps_what_it_returns() {
    let mut state = State::new();
    assert_eq!(state.update(Action::SelectImage), vec![Effect::PickImage]);
    assert_eq!(state, State::new());
    assert!(state.update(picked(Some(IMAGE))).is_empty());
    assert_eq!(state.view(), showing(Some(IMAGE)));
    assert_eq!(
        state.update(Action::Search),
        vec![Effect::SearchImage(IMAGE.to_owned())]
    );
    // Closing the picker without a choice clears the image.
    assert!(state.update(picked(None)).is_empty());
    assert_eq!(state.view(), showing(None));
}

#[test]
fn a_recreated_screen_keeps_its_image() {
    let mut state = State::new();
    state.update(picked(Some(IMAGE)));
    let restored = state.clone();
    assert_eq!(restored.view(), showing(Some(IMAGE)));
    assert_eq!(restored, state);
}
