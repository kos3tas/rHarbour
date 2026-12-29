//! Windows over the debugger: messages, input, values, SETs, colors and
//! work areas.

use crate::edit::Line;
use crate::screen::{attribute, move_in_list, scroll_to, Rect};
use crate::ui::{short_value, type_letter, Ui};
use crate::{color, source, Breakpoint};
use rharbour_runtime::gt::{key, mouse, SC_NONE};
use rharbour_vm::debug::{Container, Variable};

/// Colors of a window over the others.
#[derive(Clone, Copy)]
pub(crate) struct Modal {
    pub text: u8,
    pub selected: u8,
}

/// A list in a window over the others.
#[derive(Default)]
struct List {
    current: usize,
    first: usize,
}

/// Text of an expression that gives a string.
fn string_literal(text: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut plain = String::new();
    let end = |plain: &mut String, parts: &mut Vec<String>| {
        let text = std::mem::take(plain);
        if !text.is_empty() {
            let quotes = [('"', '"'), ('\'', '\''), ('[', ']')];
            let (open, close) = quotes
                .into_iter()
                .find(|(_, close)| !text.contains(*close))
                .unwrap_or(quotes[0]);
            parts.push(format!("{open}{text}{close}"));
        }
    };
    for ch in text.chars() {
        let mixed = ch == '"' && plain.contains('\'') || ch == '\'' && plain.contains('"');
        if ch.is_ascii_control() {
            end(&mut plain, &mut parts);
            parts.push(format!("Chr({})", ch as u32));
            continue;
        }
        if mixed {
            end(&mut plain, &mut parts);
        }
        plain.push(ch);
    }
    end(&mut plain, &mut parts);
    match parts.is_empty() {
        true => "\"\"".to_string(),
        false => parts.join("+"),
    }
}

/// Cuts a message to lines.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.lines() {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let mut word: Vec<char> = word.chars().collect();
            if !line.is_empty() && line.chars().count() + 1 + word.len() > width {
                lines.push(std::mem::take(&mut line));
            }
            while word.len() > width {
                lines.push(word.drain(..width).collect());
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.extend(word);
        }
        lines.push(line);
    }
    lines
}

impl Ui<'_> {
    pub fn modal(&self) -> Modal {
        let (text, selected) = if self.d.set.mono { ("N/W", "W/N") } else { ("N/W", "N/BG") };
        Modal {
            text: attribute(text),
            selected: attribute(selected),
        }
    }

    /// A message that waits for a key.
    pub fn alert(&mut self, text: &str) {
        let below = self.scr.save();
        let (bottom, right) = (self.scr.max_row(), self.scr.max_col());
        let lines = wrap(text, (right - 11).max(10) as usize);
        let width = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0).max(10) as i32;
        let height = lines.len() as i32 + 3;
        let (top, left) = ((bottom - height) / 2, (right - width - 3) / 2);
        let area = Rect::new(top.max(0), left, top.max(0) + height, left + width + 3);
        let color = attribute(if self.d.set.mono { "W+/N" } else { "W+/R" });
        self.scr.fill(area, color);
        self.scr.frame(area, false, color);
        let center = |text: &str| left + 2 + (width - text.chars().count() as i32) / 2;
        for (row, line) in (area.top + 1..).zip(&lines) {
            self.scr.text(row, center(line), line, color);
        }
        let button = attribute(if self.d.set.mono { "N/W" } else { "W+/B" });
        self.scr.text(area.bottom - 1, center(" Ok "), " Ok ", button);
        self.scr.shadow(area);
        self.scr.cursor(0, 0, SC_NONE);
        self.key();
        self.scr.restore(&below);
    }

    /// Asks for a line of text; `None` after Esc.
    pub fn input(&mut self, title: &str, text: &str) -> Option<String> {
        let below = self.scr.save();
        let (bottom, right) = (self.scr.max_row(), self.scr.max_col());
        let top = bottom / 2 - 2;
        let area = Rect::new(top, 5, top + 2, right - 5);
        let modal = self.modal();
        let mut line = Line::new(text);
        // The first typed character replaces the offered text.
        let mut fresh = !text.is_empty();
        let answer = loop {
            self.scr.window(area, title, false, modal.text);
            self.scr.shadow(area);
            let color = if fresh { modal.selected } else { modal.text };
            let (col, style) = line.draw(&mut self.scr, top + 1, 6, area.cols(), color);
            self.scr.cursor(top + 1, col, style);
            match self.key() {
                key::ESC => break None,
                key::ENTER => break Some(line.text()),
                mouse::K_LBUTTONDOWN => {
                    let (row, col) = self.scr.mouse();
                    if !area.contains(row, col) || (row == top && col <= area.left + 3) {
                        break None;
                    }
                }
                key => {
                    if fresh && self.scr.char_of(key).is_some() {
                        line.set("");
                    }
                    fresh = false;
                    line.key(key, &self.scr);
                }
            }
        };
        self.scr.restore(&below);
        answer
    }

    /// Draws items on the rows inside `area`.
    fn draw_items(&mut self, area: Rect, items: &[String], list: &mut List, focused: bool) {
        list.current = list.current.min(items.len().saturating_sub(1));
        scroll_to(&mut list.first, list.current, items.len(), area.rows());
        let modal = self.modal();
        for (row, i) in (area.top + 1..area.bottom).zip(list.first..) {
            let color = if focused && i == list.current { modal.selected } else { modal.text };
            let item = items.get(i).map_or("", String::as_str);
            let color = if i < items.len() { color } else { modal.text };
            self.scr.field(row, area.left + 1, item, area.cols(), color);
        }
    }

    /// Moves in a list by a key or the mouse. `Some(true)`: the item was
    /// chosen, `Some(false)`: the window was closed.
    fn list_key(&mut self, key: i32, area: Rect, list: &mut List, len: usize) -> Option<bool> {
        match key {
            key::ESC => return Some(false),
            key::ENTER => return (len > 0).then_some(true),
            mouse::K_LBUTTONDOWN | mouse::K_LDBLCLK => {
                let (row, col) = self.scr.mouse();
                if !area.contains(row, col) || (row == area.top && col <= area.left + 3) {
                    return Some(false);
                }
                let at = list.first as i32 + row - area.top - 1;
                if row > area.top && row < area.bottom && (at as usize) < len {
                    list.current = at as usize;
                    return (key == mouse::K_LDBLCLK).then_some(true);
                }
            }
            _ => {
                move_in_list(key, &mut list.current, len, area.rows());
            }
        }
        None
    }

    /// Shows a list and waits for a key.
    fn list_step(&mut self, title: &str, area: Rect, items: &[String], list: &mut List) -> i32 {
        let modal = self.modal();
        self.scr.window(area, title, true, modal.text);
        self.draw_items(area, items, list, true);
        self.scr.shadow(area);
        self.scr.cursor(0, 0, SC_NONE);
        self.key()
    }

    /// Lets the user choose one of the items.
    fn choose(&mut self, title: &str, items: &[String]) -> Option<usize> {
        if items.is_empty() {
            return None;
        }
        let below = self.scr.save();
        let area = self.list_area(items);
        let mut list = List::default();
        let answer = loop {
            let key = self.list_step(title, area, items, &mut list);
            match self.list_key(key, area, &mut list, items.len()) {
                Some(true) => break Some(list.current),
                Some(false) => break None,
                None => {}
            }
        };
        self.scr.restore(&below);
        answer
    }

    /// A window in the middle, large enough for the items.
    fn list_area(&self, items: &[String]) -> Rect {
        let (bottom, right) = (self.scr.max_row(), self.scr.max_col());
        let width = items.iter().map(|item| item.chars().count()).max().unwrap_or(0) as i32;
        let width = width.clamp(30, (right - 11).max(30));
        let height = (items.len() as i32).clamp(1, (bottom - 7).max(1));
        let (top, left) = ((bottom - height - 1) / 2, (right - width - 1) / 2);
        Rect::new(top, left, top + height + 1, left + width + 1)
    }

    /// File:Open: the sources of the program and any other file.
    pub fn choose_file(&mut self) {
        let mut files = self.vm.debug_files().to_vec();
        files.sort_by_key(|path| source::file_name(path).to_lowercase());
        let mut items: Vec<String> =
            files.iter().map(|path| source::file_name(path).to_string()).collect();
        items.push("Other file...".to_string());
        match self.choose("Open", &items) {
            Some(at) if at < files.len() => self.open(&files[at]),
            Some(_) => {
                if let Some(name) = self.input("File name", "").filter(|n| !n.trim().is_empty()) {
                    self.open(name.trim());
                }
            }
            None => {}
        }
    }

    /// Point:List breakpoints: Enter shows the line, Del removes it.
    pub fn list_breakpoints(&mut self) {
        let below = self.scr.save();
        let mut list = List::default();
        loop {
            let points = self.d.breakpoints.iter().enumerate();
            let items: Vec<String> = points
                .map(|(i, point)| format!("{i}) {}", self.describe_breakpoint(point)))
                .collect();
            if items.is_empty() {
                self.alert("There are no breakpoints");
                break;
            }
            let area = self.list_area(&items);
            self.scr.restore(&below);
            let key = self.list_step("Breakpoints", area, &items, &mut list);
            if key == key::DEL {
                self.d.breakpoints.remove(list.current);
                if self.d.breakpoints.is_empty() {
                    break;
                }
                continue;
            }
            match self.list_key(key, area, &mut list, items.len()) {
                Some(true) => {
                    if let Breakpoint::Line(file, line) = self.d.breakpoints[list.current] {
                        let path = self.vm.debug_files()[file].clone();
                        self.open(&path);
                        self.goto_line(line as usize);
                    }
                    break;
                }
                Some(false) => break,
                None => {}
            }
        }
        self.scr.restore(&below);
    }

    // ----- values --------------------------------------------------------

    /// Text to start the change of a value with.
    fn literal(&mut self, variable: &Variable) -> String {
        match variable.kind.as_str() {
            "Character" | "Memo" => {
                let full = match variable.expression.as_str() {
                    "" => None,
                    expression => self.evaluate(expression, true).ok(),
                };
                let text = full.map_or(variable.text.clone(), |full| full.text);
                let inner = text.strip_prefix('"').and_then(|t| t.strip_suffix('"'));
                string_literal(inner.unwrap_or(&text))
            }
            "Date" if variable.text.chars().any(|c| c.is_ascii_digit()) => {
                format!("CToD(\"{}\")", variable.text)
            }
            "Date" => "CToD(\"\")".to_string(),
            "Logical" | "Numeric" | "NIL" => variable.text.clone(),
            _ => String::new(),
        }
    }

    /// Looks into a variable, or changes it when there is nothing inside.
    pub fn inspect_part(&mut self, owner: &Container, variable: &Variable) {
        if let Some(inside) = &variable.inside {
            self.browse(&variable.name, inside);
            return;
        }
        let old = self.literal(variable);
        let Some(text) = self.input(&variable.name, &old).filter(|t| !t.trim().is_empty()) else {
            return;
        };
        if text == old {
            return;
        }
        let frame = self.frame();
        let name = variable.name.clone();
        let result = self.program(|_, vm, out| vm.debug_assign(owner, &name, frame, &text, out));
        if let Err(error) = result {
            self.alert(&error);
        }
    }

    /// `?? expression`.
    pub fn inspect_expression(&mut self, text: &str) {
        match self.evaluate(text, true) {
            Ok(value) => match &value.inside {
                Some(inside) => self.browse(text, inside),
                None => self.show_text(text, &value),
            },
            Err(error) => self.alert(&error),
        }
    }

    /// A long text in a window.
    fn show_text(&mut self, title: &str, value: &Variable) {
        let below = self.scr.save();
        let mut list = List::default();
        let area = Rect::new(2, 5, self.scr.max_row() - 4, self.scr.max_col() - 5);
        let mut lines = vec![format!("Type: {}", value.kind)];
        for line in value.text.lines() {
            let line: Vec<char> = source::expand_tabs(line, self.d.set.tab).chars().collect();
            let parts = line.chunks(area.cols().max(1));
            lines.extend(parts.map(|part| part.iter().collect::<String>()));
        }
        loop {
            let key = self.list_step(title, area, &lines, &mut list);
            if self.list_key(key, area, &mut list, lines.len()).is_some() {
                break;
            }
        }
        self.scr.restore(&below);
    }

    /// The items of an array or a hash, the variables of an object.
    fn browse(&mut self, title: &str, container: &Container) {
        let below = self.scr.save();
        let mut list = List::default();
        let is_array = self.vm.debug_is_array(container);
        let methods = self.vm.debug_methods(container);
        let area = Rect::new(2, 5, self.scr.max_row() - 4, self.scr.max_col() - 5);
        // Arrays can be long: only the shown items are read.
        loop {
            let mark = self.vm.debug_mark();
            let (len, from, parts) = if is_array {
                let len = self.vm.debug_len(container);
                list.current = list.current.min(len.saturating_sub(1));
                scroll_to(&mut list.first, list.current, len, area.rows());
                (len, list.first, self.inside(container, list.first, Some(area.rows())))
            } else {
                let parts = self.inside(container, 0, None);
                (parts.len() + methods.len(), 0, parts)
            };
            let width = parts.iter().map(|part| part.name.chars().count()).max().unwrap_or(0);
            let width = width.min(area.cols() / 2);
            let mut items = vec![String::new(); from];
            items.extend(parts.iter().map(|part| {
                let name: String = part.name.chars().take(width).collect();
                format!("{name:width$}  {}  {}", type_letter(part), short_value(part))
            }));
            let names = methods.iter().map(|name| format!("{name:width$}  Method"));
            items.extend(names);
            items.resize(len.max(items.len()), String::new());
            let key = self.list_step(title, area, &items, &mut list);
            match self.list_key(key, area, &mut list, len) {
                Some(true) => {
                    if let Some(part) = parts.get(list.current.wrapping_sub(from)) {
                        self.inspect_part(container, part);
                    }
                }
                Some(false) => break,
                None => {}
            }
            self.vm.debug_release(mark);
        }
        self.scr.restore(&below);
    }

    // ----- settings ------------------------------------------------------

    /// View:Sets.
    pub fn view_sets(&mut self) {
        let below = self.scr.save();
        let mut list = List::default();
        let area = Rect::new(1, 8, self.scr.max_row() - 2, self.scr.max_col() - 8);
        loop {
            let mark = self.vm.debug_mark();
            let values: Vec<Variable> = SETS
                .iter()
                .map(|(number, _)| {
                    self.evaluate(&format!("Set({number})"), false).unwrap_or_else(|error| Variable {
                        name: String::new(),
                        text: error,
                        kind: String::new(),
                        inside: None,
                        items: None,
                        expression: String::new(),
                    })
                })
                .collect();
            let items: Vec<String> = SETS
                .iter()
                .zip(&values)
                .map(|((_, name), value)| format!("{name:14} {}", short_value(value)))
                .collect();
            let key = self.list_step("System Settings[1..47]", area, &items, &mut list);
            match self.list_key(key, area, &mut list, items.len()) {
                Some(true) => {
                    let (number, name) = SETS[list.current];
                    let old = self.literal(&values[list.current]);
                    let text = self.input(name, &old).filter(|t| !t.trim().is_empty() && *t != old);
                    if let Some(text) = text {
                        if let Err(error) = self.evaluate(&format!("Set({number}, {text})"), false) {
                            self.alert(&error);
                        }
                    }
                }
                Some(false) => break,
                None => {}
            }
            self.vm.debug_release(mark);
        }
        self.scr.restore(&below);
    }

    /// Options:Colors.
    pub fn view_colors(&mut self) {
        let mut list = List::default();
        loop {
            self.draw();
            let set = self.d.set.colors.iter();
            let items: Vec<String> = color::NAMES
                .iter()
                .zip(set)
                .map(|(name, value)| format!("{name:15} \"{value}\""))
                .collect();
            let area = self.list_area(&items);
            let key = self.list_step("Debugger Colors[1..11]", area, &items, &mut list);
            match self.list_key(key, area, &mut list, items.len()) {
                Some(true) => {
                    let at = list.current;
                    let old = self.d.set.colors[at].clone();
                    if let Some(text) = self.input(color::NAMES[at], &old) {
                        let text = text.trim().trim_matches('"');
                        if !text.is_empty() {
                            self.d.set.colors[at] = text.to_uppercase();
                        }
                    }
                }
                Some(false) => break,
                None => {}
            }
        }
    }

    // ----- work areas ----------------------------------------------------

    fn area_value(&mut self, area: u16, expression: &str) -> String {
        match self.evaluate(&format!("({area})->({expression})"), false) {
            Ok(value) if value.kind == "Character" => value.text.trim_matches('"').to_string(),
            Ok(value) => value.text,
            Err(error) => format!("<{error}>"),
        }
    }

    /// Name, type, length and decimals of the fields of an area.
    fn structure(&mut self, area: u16) -> Vec<String> {
        let Ok(rows) = self.evaluate(&format!("({area})->(DbStruct())"), false) else {
            return Vec::new();
        };
        let Some(rows) = rows.inside else {
            return Vec::new();
        };
        let mut fields = Vec::new();
        for row in self.inside(&rows, 0, None) {
            let Some(row) = row.inside else { continue };
            let parts = self.inside(&row, 0, None);
            let part = |i: usize| {
                let text = parts.get(i).map_or("", |part: &Variable| part.text.as_str());
                text.trim_matches('"').trim().to_string()
            };
            fields.push(format!("{:10} {:1} {:>5} {:>2}", part(0), part(1), part(2), part(3)));
        }
        fields
    }

    /// View:WorkAreas: the areas, the state of the selected one and its
    /// fields with the values of the record.
    pub fn work_areas(&mut self) {
        let below = self.scr.save();
        let mut areas = List::default();
        let mut fields = List::default();
        let mut in_fields = false;
        let mark = self.vm.debug_mark();
        let mut first = true;
        loop {
            self.vm.debug_release(mark);
            let open: Vec<(u16, Variable)> = self
                .inside(&Container::Areas, 0, None)
                .into_iter()
                .filter_map(|area| match area.inside {
                    Some(Container::Area(number)) => Some((number, area)),
                    _ => None,
                })
                .collect();
            if open.is_empty() {
                self.alert("No workareas in use");
                break;
            }
            if std::mem::take(&mut first) {
                let current = self.vm.debug_current_area().map(|(number, _)| number);
                let at = open.iter().position(|(number, _)| Some(*number) == current);
                areas.current = at.unwrap_or(0);
            }
            areas.current = areas.current.min(open.len() - 1);
            let (number, info) = (open[areas.current].0, open[areas.current].1.clone());

            let modal = self.modal();
            let right = self.scr.max_col() - 3;
            let area = Rect::new(2, 3, self.scr.max_row() - 3, right);
            self.scr.window(area, "WorkAreas", true, modal.text);
            let list_area = Rect::new(area.top, area.left, area.bottom, area.left + 16);
            let split = area.top + 9;
            let field_area = Rect::new(split, list_area.right, area.bottom, right);
            for row in area.top + 1..area.bottom {
                self.scr.text(row, list_area.right, "│", modal.text);
            }
            let line = "─".repeat(field_area.cols());
            self.scr.text(split, list_area.right, &format!("├{line}"), modal.text);

            let names: Vec<String> = open.iter().map(|(_, info)| info.name.clone()).collect();
            self.draw_items(list_area, &names, &mut areas, !in_fields);
            let status = [
                format!("Driver: {}   {}", info.kind, info.text),
                format!(
                    "Bof: {}  Eof: {}  Found: {}  Deleted: {}",
                    self.area_value(number, "Bof()"),
                    self.area_value(number, "Eof()"),
                    self.area_value(number, "Found()"),
                    self.area_value(number, "Deleted()"),
                ),
                format!("Filter: {}", self.area_value(number, "DbFilter()")),
                format!("Relation: {}", self.area_value(number, "DbRelation(1)")),
                format!(
                    "Order: {} {}",
                    self.area_value(number, "IndexOrd()"),
                    self.area_value(number, "OrdSetFocus()"),
                ),
                format!("Key: {}", self.area_value(number, "OrdKey()")),
            ];
            for (row, text) in (area.top + 2..).zip(status) {
                let width = field_area.cols().saturating_sub(1);
                self.scr.field(row, field_area.left + 2, &text, width, modal.text);
            }
            let structure = self.structure(number);
            let values = self.inside(&Container::Area(number), 0, None);
            let items: Vec<String> = structure
                .iter()
                .zip(&values)
                .map(|(field, value)| format!(" {field}  {}", short_value(value)))
                .collect();
            self.draw_items(field_area, &items, &mut fields, in_fields);
            self.scr.shadow(area);
            self.scr.cursor(0, 0, SC_NONE);

            let key = self.key();
            match key {
                key::TAB | key::SH_TAB | key::LEFT | key::RIGHT => {
                    in_fields = !in_fields && !items.is_empty();
                    continue;
                }
                mouse::K_LBUTTONDOWN | mouse::K_LDBLCLK => {
                    let (row, col) = self.scr.mouse();
                    if area.contains(row, col) {
                        in_fields = col > list_area.right && row > split;
                    }
                    if col > list_area.right && !in_fields && area.contains(row, col) {
                        continue;
                    }
                }
                _ => {}
            }
            let chosen = if in_fields {
                self.list_key(key, field_area, &mut fields, items.len())
            } else {
                let before = areas.current;
                let chosen = self.list_key(key, list_area, &mut areas, names.len());
                if areas.current != before {
                    fields = List::default();
                }
                chosen
            };
            match chosen {
                Some(false) => break,
                Some(true) if in_fields => {
                    let value = values[fields.current].clone();
                    self.inspect_part(&Container::Area(number), &value);
                }
                _ => {}
            }
        }
        self.vm.debug_release(mark);
        self.scr.restore(&below);
    }
}

/// Numbers of `Set()` with their names (`set.ch`).
const SETS: &[(u32, &str)] = &[
    (1, "Exact"),
    (2, "Fixed"),
    (3, "Decimals"),
    (4, "DateFormat"),
    (5, "Epoch"),
    (6, "Path"),
    (7, "Default"),
    (8, "Exclusive"),
    (9, "SoftSeek"),
    (10, "Unique"),
    (11, "Deleted"),
    (12, "Cancel"),
    (13, "Debug"),
    (14, "TypeAhead"),
    (15, "Color"),
    (16, "Cursor"),
    (17, "Console"),
    (18, "Alternate"),
    (19, "AltFile"),
    (20, "Device"),
    (21, "Extra"),
    (22, "ExtraFile"),
    (23, "Printer"),
    (24, "PrintFile"),
    (25, "Margin"),
    (26, "Bell"),
    (27, "Confirm"),
    (28, "Escape"),
    (29, "Insert"),
    (30, "Exit"),
    (31, "Intensity"),
    (32, "ScoreBoard"),
    (33, "Delimiters"),
    (34, "DelimChars"),
    (35, "Wrap"),
    (36, "Message"),
    (37, "MCenter"),
    (38, "ScrollBreak"),
    (39, "EventMask"),
    (40, "VideoMode"),
    (41, "MBlockSize"),
    (42, "MFileExt"),
    (43, "StrictRead"),
    (44, "Optimize"),
    (45, "AutOpen"),
    (46, "AutOrder"),
    (47, "AutoShare"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings_as_expressions() {
        assert_eq!(string_literal("abc"), "\"abc\"");
        assert_eq!(string_literal(""), "\"\"");
        assert_eq!(string_literal("a\"b"), "'a\"b'");
        assert_eq!(string_literal("a\r\nb"), "\"a\"+Chr(13)+Chr(10)+\"b\"");
        assert_eq!(string_literal("a\"b'c"), "'a\"b'+\"'c\"");
    }

    #[test]
    fn messages_wrap() {
        assert_eq!(wrap("one two three", 7), ["one two", "three"]);
        assert_eq!(wrap("abcdefgh\nx", 3), ["abc", "def", "gh", "x"]);
    }
}
