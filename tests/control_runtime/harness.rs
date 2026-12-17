#![allow(dead_code, unused_imports)]
mod engine {
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;
#[derive(Clone, Copy, Default)]
struct Placement { toggleable: bool, passthrough: bool, swipeable: bool }
#[derive(Clone, Default)]
struct CustomButton { tokens: Vec<String>, layer_id: String, hidden: bool, always_visible: bool, placement: Placement }
impl CustomButton { fn active_tokens(&self) -> Vec<String> { self.tokens.clone() } }
#[derive(Default)]
struct Settings { custom_buttons: Vec<CustomButton> }
enum Role { Ignore, Look { start: [f32;2], since: Instant, dragged: bool, held_use: bool, committed: bool } }
#[derive(Default)]
struct TouchControls {
    settings: Settings, custom_fingers: BTreeMap<u64, Vec<String>>, imported_pressed_buttons: BTreeMap<u64, usize>,
    latched_custom: BTreeSet<String>, custom_events: Vec<(String,bool)>, fingers: BTreeMap<u64,(Role,[f32;2])>,
    hide_non_always_visible: bool, clicked: bool, in_menu: bool,
}
impl TouchControls {
    fn custom_placement(&self, i: usize) -> Placement { self.settings.custom_buttons[i].placement }
    fn custom_visible_for_state(&self, i: usize, _: bool) -> bool {
        let b = &self.settings.custom_buttons[i];
        !b.hidden && (!self.hide_non_always_visible || b.always_visible)
    }
    fn custom_at(&self, p: [f32;2]) -> Option<usize> {
        let i = p[0] as usize;
        (i < self.settings.custom_buttons.len() && self.custom_visible_for_state(i, self.in_menu)).then_some(i)
    }
    fn clear(&mut self) { self.clear_custom(); self.fingers.clear(); }
    // ACTUAL_RUNTIME_METHODS
}
#[cfg(test)] mod tests {
use super::*;
fn button(tokens: &[&str], layer: &str, hidden: bool) -> CustomButton {
    CustomButton { tokens: tokens.iter().map(|s| s.to_string()).collect(), layer_id: layer.into(), hidden, ..Default::default() }
}
fn controls(buttons: Vec<CustomButton>) -> TouchControls {
    TouchControls { settings: Settings { custom_buttons: buttons }, ..Default::default() }
}
#[test] fn four_bindings_press_and_release_in_reverse_order() {
    let mut t=controls(vec![button(&["a","b","c","d"],"",false)]);
    t.imported_activate(1,0,[0.,0.]);
    assert_eq!(t.custom_events,vec![("a".into(),true),("b".into(),true),("c".into(),true),("d".into(),true)]);
    t.custom_events.clear(); t.imported_release(1);
    assert_eq!(t.custom_events,vec![("d".into(),false),("c".into(),false),("b".into(),false),("a".into(),false)]);
}
#[test] fn shared_secondary_key_releases_only_after_last_owner() {
    let mut t=controls(vec![button(&["a","shift"],"",false),button(&["b","shift"],"",false)]);
    t.imported_activate(1,0,[0.,0.]);t.imported_activate(2,1,[1.,0.]);
    t.custom_events.clear();t.imported_release(1);
    assert!(!t.custom_events.contains(&("shift".into(),false)));
    t.imported_release(2);assert!(t.custom_events.contains(&("shift".into(),false)));
}
#[test] fn mixed_visibility_drawer_toggles_as_one_group() {
    let mut t=controls(vec![button(&[],"one",false),button(&[],"one",true),button(&[],"two",true)]);
    t.imported_apply_local("action:horizon.toggle_drawer: one , two ");
    assert!(t.settings.custom_buttons.iter().all(|b|b.hidden));
    t.imported_apply_local("action:horizon.switch_layer:one,two");
    assert!(t.settings.custom_buttons.iter().all(|b|!b.hidden));
}
#[test] fn layer_hiding_releases_hidden_button_but_not_other_owners() {
    let mut t=controls(vec![button(&["shift"],"one",false),button(&["shift"],"two",false)]);
    t.imported_activate(1,0,[0.,0.]);t.imported_activate(2,1,[1.,0.]);t.custom_events.clear();
    t.imported_apply_local("action:horizon.hide_layer:one");
    assert!(!t.custom_fingers.contains_key(&1));assert!(t.custom_fingers.contains_key(&2));
    assert!(!t.custom_events.contains(&("shift".into(),false)));
    t.imported_release(2);assert!(t.custom_events.contains(&("shift".into(),false)));
}
#[test] fn show_hide_are_idempotent() {
    let mut t=controls(vec![button(&[],"one",false)]);
    for _ in 0..2 {t.imported_apply_local("action:horizon.hide_layer:one");assert!(t.settings.custom_buttons[0].hidden);}
    for _ in 0..2 {t.imported_apply_local("action:horizon.show_layer:one");assert!(!t.settings.custom_buttons[0].hidden);}
}
#[test] fn instant_text_action_never_latches_on_toggleable_button() {
    let mut b=button(&["action:horizon.send_text:/help"],"",false);b.placement.toggleable=true;
    let mut t=controls(vec![b]);t.imported_activate(1,0,[0.,0.]);
    assert!(t.latched_custom.is_empty());assert_eq!(t.custom_events.len(),2);
    assert!(t.custom_events[0].1);assert!(!t.custom_events[1].1);
}
#[test] fn visibility_toggle_retains_recovery_button_and_releases_holds() {
    let mut recovery=button(&["action:horizon.toggle_controls"],"",false);recovery.always_visible=true;
    let mut t=controls(vec![button(&["w"],"",false),recovery]);t.imported_activate(1,0,[0.,0.]);t.custom_events.clear();
    t.imported_activate(2,1,[1.,0.]);assert!(t.hide_non_always_visible);
    assert!(!t.custom_visible_for_state(0,false));assert!(t.custom_visible_for_state(1,false));
    assert!(t.custom_events.contains(&("w".into(),false)));
    t.imported_release(2);t.imported_activate(3,1,[1.,0.]);assert!(!t.hide_non_always_visible);
}
#[test] fn cancel_releases_fourth_and_held_scroll_and_clears_owners() {
    let mut t=controls(vec![button(&["a","b","c","mouse.scroll.up.held"],"",false)]);
    t.imported_activate(1,0,[0.,0.]);t.custom_events.clear();t.clear_custom();
    assert_eq!(t.custom_events.len(),4);assert!(t.custom_events.iter().all(|(_,down)|!*down));
    assert!(t.custom_fingers.is_empty());assert!(t.imported_pressed_buttons.is_empty());
}
#[test] fn hidden_toggle_releases_its_latched_keys() {
    let mut b=button(&["shift"],"one",false);b.placement.toggleable=true;
    let mut t=controls(vec![b]);t.imported_activate(1,0,[0.,0.]);t.custom_events.clear();
    t.imported_apply_local("action:horizon.hide_layer:one");assert!(t.latched_custom.is_empty());
    assert!(t.custom_events.contains(&("shift".into(),false)));
}
#[test] fn local_and_keyboard_actions_on_one_button_both_execute() {
    let mut t=controls(vec![button(&["action:horizon.show_layer:one","a"],"",false),button(&[],"one",true)]);
    t.imported_activate(1,0,[0.,0.]);assert!(!t.settings.custom_buttons[1].hidden);
    assert_eq!(t.custom_events,vec![("a".into(),true)]);
}
#[test] fn passthrough_keeps_look_role_while_keys_are_owned() {
    let mut b=button(&["a"],"",false);b.placement.passthrough=true;
    let mut t=controls(vec![b]);t.imported_activate(1,0,[0.,0.]);
    assert!(matches!(t.fingers.get(&1),Some((Role::Look{..},_))));
    assert!(!t.custom_update(1,[0.,0.],false,false));
    assert!(t.custom_update(1,[0.,0.],false,true));assert!(t.fingers.is_empty());
}
#[test] fn duplicate_mouse_actions_keep_each_click_edge() {
    let mut t=controls(vec![button(&["key.mouse.left","key.mouse.left"],"",false)]);
    t.imported_activate(1,0,[0.,0.]);assert_eq!(t.custom_events.len(),2);
    t.custom_events.clear();t.imported_release(1);assert_eq!(t.custom_events.len(),1);
}
#[test] fn passthrough_swipeable_keeps_look_and_does_not_fire_neighbor() {
    let mut a=button(&["a"],"",false);a.placement.passthrough=true;a.placement.swipeable=true;
    let mut b=button(&["b"],"",false);b.placement.swipeable=true;
    let mut t=controls(vec![a,b]);
    t.imported_activate(1,0,[0.,0.]);t.custom_events.clear();
    assert!(!t.custom_update(1,[1.,0.],false,false));
    assert!(matches!(t.fingers.get(&1),Some((Role::Look{..},_))));
    assert!(t.custom_events.is_empty());
    assert_eq!(t.imported_pressed_buttons.get(&1),Some(&0));
}
#[test] fn non_passthrough_swipeable_switches_to_neighbor() {
    let mut a=button(&["a"],"",false);a.placement.swipeable=true;
    let mut b=button(&["b"],"",false);b.placement.swipeable=true;
    let mut t=controls(vec![a,b]);
    t.imported_activate(1,0,[0.,0.]);t.custom_events.clear();
    assert!(t.custom_update(1,[1.,0.],false,false));
    assert_eq!(t.imported_pressed_buttons.get(&1),Some(&1));
    assert_eq!(t.custom_events,vec![("a".into(),false),("b".into(),true)]);
}
#[test] fn untracked_move_does_not_activate_swipeable_button() {
    let mut b=button(&["b"],"",false);b.placement.swipeable=true;
    let mut t=controls(vec![b]);
    assert!(!t.custom_update(9,[0.,0.],false,false));
    assert!(t.custom_events.is_empty());assert!(t.custom_fingers.is_empty());
}
}
}
