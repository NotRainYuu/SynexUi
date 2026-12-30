//! Tells screen readers and other assistive technology what is on the screen.

use crate::id::Id;
use crate::input::{Event, Key};
use crate::ui::{Role, Ui};
use accesskit::{Action, ActionRequest, Node, NodeId, Rect, Role as R, Toggled, TreeId, TreeInfo, TreeUpdate};
use std::collections::HashSet;

const ROOT: NodeId = NodeId(Id::ROOT.0);

/// Describe the last frame. `corner` is where the window begins, in pixels: a layer on the desktop
/// is larger than its window.
pub(crate) fn tree(ui: &Ui, title: &str, corner: [i32; 2]) -> TreeUpdate {
    let sf = ui.scale_factor() as f64;
    let mut known: HashSet<Id> = HashSet::from([Id::ROOT]);
    let all: Vec<_> = ui.semantics().iter().filter(|(id, _)| known.insert(*id)).collect();
    let mut nodes: Vec<(NodeId, Node)> = Vec::with_capacity(all.len() + 1);
    let mut root = Node::new(R::Window);
    root.set_label(title);
    nodes.push((ROOT, root));
    let index: std::collections::HashMap<Id, usize> =
        std::iter::once((Id::ROOT, 0)).chain(all.iter().enumerate().map(|(i, (id, _))| (*id, i + 1))).collect();

    let mut children: Vec<Vec<NodeId>> = vec![Vec::new(); all.len() + 1];
    for (id, s) in all {
        let mut n = Node::new(match s.role {
            Role::Label => R::Label,
            Role::Heading => R::Heading,
            Role::Button => R::Button,
            Role::Link => R::Link,
            Role::Checkbox => R::CheckBox,
            Role::Radio => R::RadioButton,
            Role::Switch => R::Switch,
            Role::Slider => R::Slider,
            Role::TextField => R::TextInput,
            Role::ComboBox => R::ComboBox,
            Role::ListItem => R::ListItem,
            Role::MenuItem => R::MenuItem,
            Role::Tab => R::Tab,
            Role::Dialog => R::Dialog,
            Role::Tooltip => R::Tooltip,
            Role::Alert => R::Alert,
            Role::Progress => R::ProgressIndicator,
            Role::Image => R::Image,
            Role::Group => R::Group,
            Role::Table => R::Table,
            Role::TreeItem => R::TreeItem,
            Role::List => R::List,
            Role::Menu => R::Menu,
        });
        // Plain text is read from the value, everything else is named by its label.
        if s.role == Role::Label {
            n.set_value(s.label.as_str());
        } else {
            n.set_label(s.label.as_str());
        }
        if let Some(v) = &s.value {
            n.set_value(v.as_str());
        }
        if let Some(on) = s.toggled {
            match s.role {
                Role::Tab | Role::ListItem | Role::TreeItem => n.set_selected(on),
                _ => n.set_toggled(if on { Toggled::True } else { Toggled::False }),
            }
        }
        if let Some(e) = s.expanded {
            n.set_expanded(e);
        }
        if !s.enabled {
            n.set_disabled();
        }
        // Read out in place of the widget that has the focus.
        if let Some(a) = s.active.filter(|a| a != id && index.contains_key(a)) {
            n.set_active_descendant(NodeId(a.0));
        }
        if s.role == Role::Alert {
            n.set_live(accesskit::Live::Polite);
        }
        if let Some(r) = ui.screen_rect(*id).filter(|r| !r.is_empty()) {
            let (x, y) = (|v: f32| v as f64 * sf - corner[0] as f64, |v: f32| v as f64 * sf - corner[1] as f64);
            n.set_bounds(Rect { x0: x(r.x), y0: y(r.y), x1: x(r.right()), y1: y(r.bottom()) });
        }
        if s.enabled {
            if ui.can_click(*id) {
                n.add_action(Action::Click);
            }
            if ui.can_focus(*id) {
                n.add_action(Action::Focus);
            }
            if s.role == Role::Slider {
                n.add_action(Action::Increment);
                n.add_action(Action::Decrement);
            }
        }
        let parent = ui.ancestors(*id).find_map(|p| index.get(&p)).copied().unwrap_or(0);
        children[parent].push(NodeId(id.0));
        nodes.push((NodeId(id.0), n));
    }
    for ((_, n), c) in nodes.iter_mut().zip(children) {
        n.set_children(c);
    }
    let focus = ui.focused().filter(|f| index.contains_key(f)).map_or(ROOT, |f| NodeId(f.0));
    TreeUpdate { nodes, tree: Some(TreeInfo::new(ROOT)), tree_id: TreeId::ROOT, focus }
}

/// Do what assistive technology asks for. Returns input to feed into the next frame.
pub(crate) fn act(ui: &mut Ui, r: &ActionRequest) -> Vec<Event> {
    let id = Id(r.target_node.0);
    let press = |key| [true, false].map(|pressed| Event::Key { key, pressed, repeat: false }).to_vec();
    match r.action {
        Action::Click => {
            ui.click(id);
            Vec::new()
        }
        Action::Focus => {
            ui.focus(id);
            ui.scroll_into_view(id);
            Vec::new()
        }
        Action::Increment | Action::Decrement => {
            ui.focus(id);
            press(if r.action == Action::Increment { Key::Right } else { Key::Left })
        }
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prelude::*;
    use crate::testing::Harness;
    use std::cell::Cell;

    #[test]
    fn the_tree_is_valid_and_clicks_arrive() {
        let mut t = Harness::new(400.0, 300.0);
        let n = Cell::new(0);
        let mut ui = |ui: &mut Ui| {
            ui.panel(|ui| {
                ui.heading("Title");
                if ui.button("Add").clicked() {
                    n.set(n.get() + 1);
                }
                Button::new("Off").enabled(false).show(ui);
            })
        };
        t.settle(&mut ui);
        let u = tree(&t.ui, "App", [0; 2]);
        let ids: HashSet<_> = u.nodes.iter().map(|(id, _)| *id).collect();
        assert_eq!(ids.len(), u.nodes.len());
        let kids: Vec<_> = u.nodes.iter().flat_map(|(_, n)| n.children().to_vec()).collect();
        assert_eq!(kids.len() + 1, u.nodes.len(), "every node but the root has one parent");
        assert!(kids.iter().all(|k| ids.contains(k)) && ids.contains(&u.focus));

        let add = t.id_of("Add").unwrap();
        let ask = |id: Id| ActionRequest { action: Action::Click, target_tree: TreeId::ROOT, target_node: NodeId(id.0), data: None };
        assert!(act(&mut t.ui, &ask(add)).is_empty());
        t.settle(&mut ui);
        assert_eq!(n.get(), 1);
        let off = t.id_of("Off").unwrap();
        act(&mut t.ui, &ask(off));
        act(&mut t.ui, &ask(Id::new("gone")));
        t.settle(&mut ui);
        assert_eq!(n.get(), 1);
    }

    #[test]
    fn the_row_the_arrow_keys_are_at_is_read_out() {
        let mut t = Harness::new(400.0, 300.0);
        let mut row = None;
        let mut ui = |ui: &mut Ui| {
            List::new().label("Fruit").show(ui, &mut row, &["Apple", "Banana"], |s| *s, |ui, s, _| ListRow::new(*s).show(ui));
        };
        t.settle(&mut ui);
        t.key(Modifiers::NONE, Key::Tab, &mut ui);
        t.key(Modifiers::NONE, Key::Down, &mut ui);
        t.key(Modifiers::NONE, Key::Down, &mut ui);
        let u = tree(&t.ui, "App", [0; 2]);
        let node = |id: NodeId| &u.nodes.iter().find(|(i, _)| *i == id).unwrap().1;
        let list = node(u.focus);
        assert_eq!((list.role(), list.label()), (accesskit::Role::List, Some("Fruit")));
        let row = node(list.active_descendant().unwrap());
        assert_eq!((row.label(), row.is_selected()), (Some("Banana"), Some(true)));
        assert!(list.children().contains(&list.active_descendant().unwrap()));
    }
}
