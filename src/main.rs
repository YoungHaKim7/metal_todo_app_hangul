mod gui;

/// Hangul composition — folds the jamo stream the 2-Set Korean keyboard
/// emits into composed syllables (the GUI is not a text-input client, so
/// macOS never does it for us; see the module docs).
mod hangul;

const W: f64 = 560.0;
const H: f64 = 640.0;
const MAX_INPUT_CHARS: usize = 40;
const MIN_INPUT_TEXT_SIZE: f32 = 1.5;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Priority {
    Urgent,
    Second,
    Normal,
}

impl Priority {
    fn color(self) -> gui::Color {
        match self {
            Priority::Urgent => gui::Color::RED,
            Priority::Second => gui::Color::YELLOW,
            Priority::Normal => gui::Color::rgb(0.72, 0.72, 0.78),
        }
    }

    fn badge_label(self) -> &'static str {
        match self {
            Priority::Urgent => "!",
            Priority::Second => "2",
            Priority::Normal => "3",
        }
    }

    fn next(self) -> Priority {
        match self {
            Priority::Normal => Priority::Second,
            Priority::Second => Priority::Urgent,
            Priority::Urgent => Priority::Normal,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Task {
    text: String,
    done: bool,
    priority: Priority,
}

struct Todo {
    tasks: Vec<Task>,
    selected: usize,
    input: String,
    input_priority: Priority,
}

impl Todo {
    fn new() -> Todo {
        let tasks = vec![
            Task {
                text: "Write a Metal shader".to_string(),
                done: false,
                priority: Priority::Urgent,
            },
            Task {
                text: "Ship the ObjC ABI layer".to_string(),
                done: true,
                priority: Priority::Second,
            },
            Task {
                text: "Buy a magical keyboard".to_string(),
                done: false,
                priority: Priority::Normal,
            },
        ];
        Todo {
            tasks,
            selected: 0,
            input: String::new(),
            input_priority: Priority::Normal,
        }
    }

    fn clamp_selected(&mut self) {
        if self.tasks.is_empty() {
            self.selected = 0;
        } else if self.selected >= self.tasks.len() {
            self.selected = self.tasks.len() - 1;
        }
    }

    fn add_task(&mut self) {
        if !self.input.trim().is_empty() {
            let task = Task {
                text: self.input.clone(),
                done: false,
                priority: self.input_priority,
            };
            let insert_idx = match task.priority {
                Priority::Urgent => 0,
                Priority::Second | Priority::Normal => self
                    .tasks
                    .iter()
                    .take_while(|t| t.priority == Priority::Urgent)
                    .count(),
            };
            self.tasks.insert(insert_idx, task);
            self.selected = insert_idx;
        }
        self.input.clear();
    }

    fn backspace(&mut self) {
        // Only erase from the input buffer; never delete tasks from the list.
        self.input.pop();
    }

    fn clear_completed(&mut self) {
        self.tasks.retain(|t| !t.done);
        self.clamp_selected();
    }

    fn cycle_priority(&mut self, idx: usize) {
        let Some(task) = self.tasks.get_mut(idx) else {
            return;
        };
        task.priority = task.priority.next();
        if task.priority == Priority::Urgent && idx > 0 {
            let moved = self.tasks.remove(idx);
            self.tasks.insert(0, moved);
            self.selected = 0;
        } else {
            self.selected = idx;
        }
    }

    fn move_up(&mut self, idx: usize) {
        if idx > 0 && idx < self.tasks.len() {
            self.tasks.swap(idx, idx - 1);
            self.selected = idx - 1;
        }
    }

    fn move_down(&mut self, idx: usize) {
        if idx + 1 < self.tasks.len() {
            self.tasks.swap(idx, idx + 1);
            self.selected = idx + 1;
        }
    }

    fn move_to_top(&mut self, idx: usize) {
        if idx > 0 && idx < self.tasks.len() {
            let task = self.tasks.remove(idx);
            self.tasks.insert(0, task);
            self.selected = 0;
        }
    }

    fn move_to_bottom(&mut self, idx: usize) {
        if idx + 1 < self.tasks.len() {
            let task = self.tasks.remove(idx);
            self.tasks.push(task);
            self.selected = self.tasks.len() - 1;
        }
    }
}

fn point_in_rect(px: f32, py: f32, x: f32, y: f32, w: f32, h: f32) -> bool {
    px >= x && px <= x + w && py >= y && py <= y + h
}

#[derive(Copy, Clone)]
enum RowAction {
    Toggle(usize),
    CyclePriority(usize),
    MoveTop(usize),
    MoveUp(usize),
    MoveDown(usize),
    MoveBottom(usize),
}

fn main() {
    let mut todo = Todo::new();
    let app = gui::App::new_points("081 - Todo App", W, H);
    app.run(move |f| {
        f.set_clear(gui::Color::rgb(0.10, 0.10, 0.14));

        let (mx, my) = f.mouse();
        let clicked = f.input.mouse_pressed();

        let margin = 20.0;
        let row_h = 44.0;
        let input_h = 56.0;
        let top = 132.0;

        // Header.
        f.text(margin, 24.0, 5.0, "TODO", gui::Color::WHITE);
        let done_count = todo.tasks.iter().filter(|t| t.done).count();
        let stats = format!("{} DONE / {} TOTAL", done_count, todo.tasks.len());
        f.text(
            W as f32 - margin - f.text_width(2.5, &stats),
            34.0,
            2.5,
            &stats,
            gui::Color::GRAY,
        );

        // Input line + priority selector pills on the right.
        let prio_btn_w = 30.0;
        let prio_btn_h = 34.0;
        let prio_gap = 6.0;
        let prio_total_w = 3.0 * prio_btn_w + 2.0 * prio_gap;
        let in_rect = (
            margin,
            top - input_h - 8.0,
            W as f32 - 2.0 * margin - prio_total_w - 10.0,
            input_h,
        );
        f.rect(
            in_rect.0,
            in_rect.1,
            in_rect.2,
            in_rect.3,
            gui::Color::rgb(0.16, 0.16, 0.22),
        );
        f.frame_rect(
            in_rect.0,
            in_rect.1,
            in_rect.2,
            in_rect.3,
            2.0,
            todo.input_priority.color(),
        );

        // Priority selector buttons for new tasks: Urgent (Red), Second (Yellow), Normal (Gray).
        let prio_start_x = in_rect.0 + in_rect.2 + 10.0;
        let prio_y = in_rect.1 + (in_rect.3 - prio_btn_h) * 0.5;
        let priorities = [Priority::Urgent, Priority::Second, Priority::Normal];
        for (idx, prio) in priorities.iter().enumerate() {
            let bx = prio_start_x + idx as f32 * (prio_btn_w + prio_gap);
            let hovered = point_in_rect(mx, my, bx, prio_y, prio_btn_w, prio_btn_h);
            let active = todo.input_priority == *prio;
            let fill = if active {
                prio.color()
            } else if hovered {
                gui::Color::lerp(gui::Color::rgb(0.18, 0.18, 0.24), prio.color(), 0.45)
            } else {
                gui::Color::rgb(0.18, 0.18, 0.24)
            };
            f.rect(bx, prio_y, prio_btn_w, prio_btn_h, fill);
            f.frame_rect(
                bx,
                prio_y,
                prio_btn_w,
                prio_btn_h,
                if active { 2.0 } else { 1.0 },
                if active {
                    gui::Color::WHITE
                } else {
                    prio.color()
                },
            );
            let label = prio.badge_label();
            let text_color = if active {
                gui::Color::BLACK
            } else {
                prio.color()
            };
            f.text_center(
                bx + prio_btn_w * 0.5,
                prio_y + (prio_btn_h - 7.0 * 2.25) * 0.5,
                2.25,
                label,
                text_color,
            );
            if clicked && hovered {
                todo.input_priority = *prio;
            }
        }

        let max_input_text_w = in_rect.2 - 24.0;
        let prompt = "> ";
        let cursor = if (f.time % 1.0) < 0.5 { "_" } else { " " };
        let line = format!("{prompt}{}{cursor}", todo.input);
        let mut input_size = 3.0;
        while input_size > MIN_INPUT_TEXT_SIZE && f.text_width(input_size, &line) > max_input_text_w
        {
            input_size -= 0.25;
        }
        f.text(
            in_rect.0 + 12.0,
            in_rect.1 + (in_rect.3 - 7.0 * input_size) * 0.5,
            input_size,
            &line,
            gui::Color::WHITE,
        );

        // Task rows.
        let list_bottom_limit = H as f32 - 98.0;
        let row_w = W as f32 - 2.0 * margin;
        let icon_w = 24.0;
        let icon_h = 26.0;
        let icon_gap = 4.0;
        let icons_total_w = 4.0 * icon_w + 3.0 * icon_gap;
        let icons_start_x = margin + row_w - icons_total_w - 8.0;

        let mut row_action: Option<RowAction> = None;
        let task_count = todo.tasks.len();

        for (i, task) in todo.tasks.iter().enumerate() {
            let y = top + i as f32 * (row_h + 6.0);
            if y + row_h > list_bottom_limit {
                break;
            }
            let selected = i == todo.selected;
            let hovered = point_in_rect(mx, my, margin, y, row_w, row_h);
            let bg = if selected {
                gui::Color::rgb(0.22, 0.28, 0.44)
            } else if hovered {
                gui::Color::rgb(0.18, 0.18, 0.24)
            } else {
                gui::Color::rgb(0.15, 0.15, 0.20)
            };
            f.rect(margin, y, row_w, row_h, bg);

            // Left priority color bar.
            let prio_color = task.priority.color();
            f.rect(margin, y, 5.0, row_h, prio_color);

            // Checkbox.
            let cb = 20.0;
            let cb_x = margin + 14.0;
            let cb_y = y + (row_h - cb) * 0.5;
            f.rect(
                cb_x,
                cb_y,
                cb,
                cb,
                if task.done {
                    gui::Color::rgb(0.25, 0.85, 0.45)
                } else {
                    gui::Color::rgb(0.3, 0.3, 0.38)
                },
            );
            if task.done {
                f.text(cb_x + 2.0, cb_y - 1.0, 3.0, "X", gui::Color::BLACK);
            }

            // Clickable priority badge.
            let pb = 18.0;
            let pb_x = margin + 42.0;
            let pb_y = y + (row_h - pb) * 0.5;
            let pb_hovered = point_in_rect(mx, my, pb_x, pb_y, pb, pb);
            f.rect(
                pb_x,
                pb_y,
                pb,
                pb,
                if pb_hovered {
                    gui::Color::lerp(prio_color, gui::Color::WHITE, 0.25)
                } else {
                    prio_color
                },
            );
            f.text_center(
                pb_x + pb * 0.5,
                pb_y + (pb - 7.0 * 1.75) * 0.5,
                1.75,
                task.priority.badge_label(),
                gui::Color::BLACK,
            );

            // Task text + strikethrough when done.
            let text_x = margin + 68.0;
            let max_task_w = icons_start_x - text_x - 8.0;
            let mut task_size = 2.5;
            while task_size > 1.25 && f.text_width(task_size, &task.text) > max_task_w {
                task_size -= 0.25;
            }
            let text_color = if task.done {
                gui::Color::rgb(0.45, 0.45, 0.50)
            } else {
                prio_color
            };
            f.text(
                text_x,
                y + (row_h - 7.0 * task_size) * 0.5,
                task_size,
                &task.text,
                text_color,
            );
            if task.done {
                let tw = f.text_width(task_size, &task.text).min(max_task_w);
                f.line(
                    text_x,
                    y + row_h * 0.5,
                    text_x + tw,
                    y + row_h * 0.5,
                    2.0,
                    gui::Color::GRAY,
                );
            }

            // Vertical position icons: "⏶" top, "↑" up, "↓" down, "⏷" bottom.
            let icon_y = y + (row_h - icon_h) * 0.5;
            let buttons = [
                ("⏶", i > 0, RowAction::MoveTop(i)),
                ("↑", i > 0, RowAction::MoveUp(i)),
                ("↓", i + 1 < task_count, RowAction::MoveDown(i)),
                ("⏷", i + 1 < task_count, RowAction::MoveBottom(i)),
            ];
            let mut hit_icon = false;
            for (b_idx, (glyph, enabled, action)) in buttons.iter().enumerate() {
                let bx = icons_start_x + b_idx as f32 * (icon_w + icon_gap);
                let b_hovered = point_in_rect(mx, my, bx, icon_y, icon_w, icon_h);
                let b_bg = if !*enabled {
                    gui::Color::rgb(0.13, 0.13, 0.17)
                } else if b_hovered {
                    gui::Color::rgb(0.32, 0.36, 0.52)
                } else {
                    gui::Color::rgb(0.20, 0.22, 0.30)
                };
                let b_fg = if !*enabled {
                    gui::Color::rgb(0.32, 0.32, 0.38)
                } else if b_hovered {
                    gui::Color::WHITE
                } else {
                    gui::Color::rgb(0.82, 0.84, 0.90)
                };
                f.rect(bx, icon_y, icon_w, icon_h, b_bg);
                f.text_center(
                    bx + icon_w * 0.5,
                    icon_y + (icon_h - 7.0 * 2.0) * 0.5,
                    2.0,
                    glyph,
                    b_fg,
                );
                if b_hovered {
                    hit_icon = true;
                    if clicked && *enabled {
                        row_action = Some(*action);
                    }
                }
            }

            if clicked && hovered && !hit_icon {
                if pb_hovered {
                    row_action = Some(RowAction::CyclePriority(i));
                } else {
                    row_action = Some(RowAction::Toggle(i));
                }
            }
        }

        if let Some(action) = row_action {
            match action {
                RowAction::Toggle(i) => {
                    todo.selected = i;
                    if let Some(t) = todo.tasks.get_mut(i) {
                        t.done = !t.done;
                    }
                }
                RowAction::CyclePriority(i) => todo.cycle_priority(i),
                RowAction::MoveTop(i) => todo.move_to_top(i),
                RowAction::MoveUp(i) => todo.move_up(i),
                RowAction::MoveDown(i) => todo.move_down(i),
                RowAction::MoveBottom(i) => todo.move_to_bottom(i),
            }
        }

        // Empty state.
        if todo.tasks.is_empty() {
            f.text_center(
                f.width * 0.5,
                top + 60.0,
                3.0,
                "NOTHING TO DO. TYPE A TASK AND PRESS ENTER.",
                gui::Color::GRAY,
            );
        }

        // Bottom button: delete all completed tasks.
        let clear_btn_h = 34.0;
        let clear_btn_y = H as f32 - 86.0;
        let clear_btn_w = W as f32 - 2.0 * margin;
        let clear_hovered = point_in_rect(mx, my, margin, clear_btn_y, clear_btn_w, clear_btn_h);
        let clear_enabled = done_count > 0;
        let clear_bg = if !clear_enabled {
            gui::Color::rgb(0.16, 0.16, 0.20)
        } else if clear_hovered {
            gui::Color::rgb(0.82, 0.24, 0.28)
        } else {
            gui::Color::rgb(0.62, 0.18, 0.22)
        };
        let clear_border = if clear_enabled {
            gui::Color::rgb(0.95, 0.35, 0.38)
        } else {
            gui::Color::rgb(0.25, 0.25, 0.30)
        };
        f.rect(margin, clear_btn_y, clear_btn_w, clear_btn_h, clear_bg);
        f.frame_rect(
            margin,
            clear_btn_y,
            clear_btn_w,
            clear_btn_h,
            1.5,
            clear_border,
        );
        let clear_label = format!("DELETE COMPLETED ({done_count})");
        f.text_center(
            margin + clear_btn_w * 0.5,
            clear_btn_y + (clear_btn_h - 7.0 * 2.25) * 0.5,
            2.25,
            &clear_label,
            if clear_enabled {
                gui::Color::WHITE
            } else {
                gui::Color::GRAY
            },
        );
        if clicked && clear_hovered && clear_enabled {
            todo.clear_completed();
        }

        // Keyboard + pasteboard text: restrict input so it never overflows
        // the input box bounds or the 40-character cap.
        for ch in f.input.text().chars() {
            if ch.is_control() {
                continue;
            }
            let mut candidate = todo.input.clone();
            candidate.push(ch);
            let composed = hangul::compose(&candidate);
            let preview = format!("{prompt}{composed}_");
            if composed.chars().count() <= MAX_INPUT_CHARS
                && f.text_width(MIN_INPUT_TEXT_SIZE, &preview) <= max_input_text_w
            {
                todo.input = composed;
            }
        }

        // ⌘C copies and ⌘X cuts the pending input.
        if f.input.cmd() && f.input.key_pressed(gui::key::C) && !todo.input.is_empty() {
            f.set_clipboard(&todo.input);
        }
        if f.input.cmd() && f.input.key_pressed(gui::key::X) && !todo.input.is_empty() {
            f.set_clipboard(&todo.input);
            todo.input.clear();
        }
        if f.input.key_pressed(gui::key::ENTER) {
            todo.add_task();
        }
        if f.input.key_pressed(gui::key::BACKSPACE) {
            todo.backspace();
        }
        if f.input.key_pressed(gui::key::UP) && !todo.tasks.is_empty() {
            todo.selected = todo.selected.saturating_sub(1);
        }
        if f.input.key_pressed(gui::key::DOWN)
            && !todo.tasks.is_empty()
            && todo.selected < todo.tasks.len() - 1
        {
            todo.selected += 1;
        }

        // SPACE toggles the selected task — only while the input is empty.
        if f.input.key_pressed(gui::key::SPACE)
            && todo.input.is_empty()
            && let Some(t) = todo.tasks.get_mut(todo.selected)
        {
            t.done = !t.done;
        }

        if f.input.key_pressed(gui::key::D)
            && todo.input.is_empty()
            && !todo.tasks.is_empty()
            && todo.selected < todo.tasks.len()
        {
            todo.tasks.remove(todo.selected);
            todo.clamp_selected();
        }

        f.text(
            margin,
            H as f32 - 38.0,
            1.75,
            "TYPE + ENTER ADD - CLICK BADGE PRIORITY - SPACE TOGGLE - D DELETE",
            gui::Color::GRAY,
        );
        f.text(
            margin,
            H as f32 - 20.0,
            1.75,
            "CMD+C COPY - CMD+V PASTE - CMD+X CUT - LOWERCASE + KOREAN OK",
            gui::Color::GRAY,
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backspace_on_empty_input_does_not_delete_tasks() {
        let mut todo = Todo::new();
        let initial_len = todo.tasks.len();
        todo.input.clear();
        todo.backspace();
        assert_eq!(todo.tasks.len(), initial_len);
    }

    #[test]
    fn clear_completed_removes_only_done_tasks() {
        let mut todo = Todo::new();
        todo.tasks[0].done = true;
        todo.tasks[1].done = true;
        todo.tasks[2].done = false;
        todo.clear_completed();
        assert_eq!(todo.tasks.len(), 1);
        assert_eq!(todo.tasks[0].text, "Buy a magical keyboard");
        assert!(!todo.tasks[0].done);
    }

    #[test]
    fn urgent_task_placed_at_very_top() {
        let mut todo = Todo::new();
        todo.input = "Server down".to_string();
        todo.input_priority = Priority::Urgent;
        todo.add_task();
        assert_eq!(todo.tasks[0].text, "Server down");
        assert_eq!(todo.tasks[0].priority, Priority::Urgent);
    }

    #[test]
    fn cycling_priority_to_urgent_moves_to_top() {
        let mut todo = Todo::new();
        // Index 1 starts as Second -> next is Urgent.
        todo.cycle_priority(1);
        assert_eq!(todo.tasks[0].text, "Ship the ObjC ABI layer");
        assert_eq!(todo.tasks[0].priority, Priority::Urgent);
    }

    #[test]
    fn reorder_operations_work() {
        let mut todo = Todo::new();
        todo.move_down(0);
        assert_eq!(todo.tasks[1].text, "Write a Metal shader");
        todo.move_up(1);
        assert_eq!(todo.tasks[0].text, "Write a Metal shader");
        todo.move_to_bottom(0);
        assert_eq!(todo.tasks[2].text, "Write a Metal shader");
        todo.move_to_top(2);
        assert_eq!(todo.tasks[0].text, "Write a Metal shader");
    }
}
