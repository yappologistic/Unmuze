//! Whatever a person and the core do, in any order.

use super::*;

/// Numbers that are the same in every run (xorshift, <https://www.jstatsoft.org/article/view/v008i14>).
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 >> 33).unwrap() % sides
    }
}

/// Does something, and says what.
fn step(window: &mut Runtime<State>, dice: &mut Dice) -> String {
    let (key, cmd) = match dice.roll(12) {
        0 | 1 => (Key::Tab, false),
        2 => (Key::Escape, false),
        3 => (Key::Enter, false),
        4 => (Key::Down, false),
        5 => (Key::Text("a".into()), false),
        6 => {
            let all = ['1', '2', '3', '4', '5', 'b', 'f', 'k', 'l', ','];
            (Key::Command(all[dice.roll(all.len())]), true)
        }
        7 => {
            let event = match dice.roll(3) {
                0 => Event::Queue(scenes::running(3)),
                1 => Event::Queue(scenes::running(1)),
                _ => Event::Library(fixtures::library(5, Grouping::None)),
            };
            window.update(|state, tx| {
                state.apply(event, tx);
            });
            return "the core spoke".to_owned();
        }
        8 if dice.roll(9) == 0 => {
            window.update(|state, _| {
                state.died(Dead {
                    message: "It ended.".to_owned(),
                    detail: String::new(),
                });
            });
            return "the core stopped".to_owned();
        }
        _ => {
            let elements = window.elements().into_iter();
            let mut keys: Vec<_> = elements
                .filter(|el| el.focusable && !el.inert && !el.exiting)
                .filter(|el| (2..4).all(|side| el.visible[side] > 0.6 * el.rect[side].max(1.0)))
                .filter_map(|el| el.key)
                .collect();
            let key = keys.swap_remove(dice.roll(keys.len()));
            window.click(key.as_str());
            return format!("click {key}");
        }
    };
    let done = format!("{key:?}");
    press(window, key, cmd);
    done
}

/// One thing at most lies over the page, the keyboard is in it, and closing it does not leave the
/// keyboard nowhere. Only Escape in a field lets go of it.
#[test]
fn one_thing_is_open_and_the_keyboard_is_never_lost() {
    for (seed, size) in (1..).zip(SIZES) {
        let mut dice = Dice(seed);
        let mut window = window(size, false, |state| {
            fixtures::get("queue").expect("a scene")(state);
            scenes::put(state, Event::Library(fixtures::library(12, Grouping::Date)));
            scenes::put(state, Event::Settings(scenes::settings()));
        });
        let focus = |window: &Runtime<State>| {
            let elements = window.elements().into_iter();
            elements.filter(|el| el.focused).find_map(|el| el.key)
        };
        let mut log = Vec::new();
        for _ in 0..150 {
            let before = focus(&window);
            let what = step(&mut window, &mut dice);
            rest(&mut window);
            let now = focus(&window);
            log.push(format!("{what}: {now:?}"));

            let state = &window.state;
            let open: Vec<&str> = [
                // The rows of a menu are named after what they choose.
                state.menu.as_ref().map(|_| ""),
                state.palette.as_ref().map(|_| "palette/"),
                state.ask.as_ref().map(|_| "ask/"),
                state.dead.as_ref().map(|_| "stopped/"),
            ]
            .into_iter()
            .flatten()
            .collect();
            assert!(open.len() < 2, "{open:?} {log:#?}");
            if let [open] = open[..] {
                let within = now.as_ref().is_some_and(|key| key.starts_with(open));
                assert!(within, "{open} {log:#?}");
            }
            let let_go = what == "Escape" || what.starts_with("click");
            assert!(before.is_none() || now.is_some() || let_go, "{log:#?}");
        }
    }
}
