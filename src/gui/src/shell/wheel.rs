//! What GuiOS did without anybody noticing, as short texts on cards that are glued on a drum. A new card comes from the top
//! and turns all others further down, until they disappear at the bottom.

use std::collections::VecDeque;
use std::rc::Rc;
use std::time::{Duration, Instant};

use super::{ICON_GAP, TEXT_ACTIVE};
use crate::activity::{Activities, Activity};
use crate::canvas::{Area, Canvas, Color, Mask, Point};
use crate::text::{CHAR_HEIGHT, CHAR_WIDTH, ICON_SIZE, Label};

const DRUM: Color = 0x39445a;
/// A new card has this color for a moment.
const NEW: Color = 0x5c9dff;
const NEW_TIME: Duration = Duration::from_secs(4);
const PROBLEM: Color = 0xffa657;

/// In interface pixels. There is no drum if it would be lower than this.
const LOWEST: i32 = 160;
const CARD_HEIGHT: i32 = 38;
const MARGIN: i32 = 10;
/// Where the newest card is: above the middle, so that there is room for more older ones.
const NEWEST: f32 = -0.6;
/// The drum behaves as if a spring pulled it to its place, so it swings a little.
const PULL: f32 = 40.0;
const BRAKE: f32 = 8.0;
const STEP: f32 = 0.004;
const KEPT: usize = 40;

struct Card {
    activity: Activity,
    mask: Rc<Mask>,
    added: Instant,
}

pub struct Wheel {
    activities: Activities,
    /// How many activities there have been, also visible ones, which have no card.
    seen: usize,
    /// How many cards there have been. The newest is the last one.
    count: usize,
    cards: VecDeque<Card>,
    /// Width in interface pixels and scale for which the cards were made.
    look: (i32, f32),
    /// Which card is at the place of the newest one, and how fast that changes.
    position: f32,
    speed: f32,
    /// How many cards the user has turned it back.
    back: f32,
    last: Option<Instant>,
}

impl Wheel {
    pub fn new(activities: Activities) -> Self {
        Self {
            activities,
            seen: 0,
            count: 0,
            cards: VecDeque::new(),
            look: (0, 1.0),
            position: -3.0,
            speed: 0.0,
            back: 0.0,
            last: None,
        }
    }

    /// Steps of the mouse wheel; down shows older cards.
    pub fn turn(&mut self, steps: i32) {
        let oldest = self.cards.len().saturating_sub(1) as f32;
        self.back = (self.back - steps as f32).clamp(0.0, oldest);
    }

    pub fn draw(&mut self, canvas: &mut Canvas, area: Area, now: Instant) {
        self.update(area.width, canvas.scale(), now);
        if area.height < LOWEST {
            return;
        }
        let drum = canvas.drum(area);
        let step = CARD_HEIGHT as f32 * canvas.scale() / drum.radius();
        let angle = |number: f32| NEWEST + (self.position - number) * step;
        canvas.drum_surface(drum, [angle(0.5).rem_euclid(step), step], DRUM);
        let first = self.count - self.cards.len();
        for (n, card) in self.cards.iter().enumerate() {
            let age = now.saturating_duration_since(card.added);
            let fresh = 1.0 - (age.as_secs_f32() / NEW_TIME.as_secs_f32()).min(1.0);
            let color = match card.activity.problem {
                true => PROBLEM,
                false => mix(TEXT_ACTIVE, NEW, fresh),
            };
            canvas.card(drum, &card.mask, angle((first + n) as f32), color);
        }
    }

    fn update(&mut self, width: i32, scale: f32, now: Instant) {
        if self.look != (width, scale) {
            self.look = (width, scale);
            for card in &mut self.cards {
                card.mask = draw_card(&card.activity, width, scale);
            }
        }
        let (new, seen) = self.activities.since(self.seen);
        self.seen = seen;
        for activity in new.into_iter().filter(|activity| !activity.visible) {
            self.count += 1;
            self.back = 0.0;
            let mask = draw_card(&activity, width, scale);
            self.cards.push_back(Card { activity, mask, added: now });
            if self.cards.len() > KEPT {
                self.cards.pop_front();
            }
        }
        let last = self.last.replace(now).unwrap_or(now);
        // After a pause it goes on from where it was.
        let mut time = now.saturating_duration_since(last).as_secs_f32().min(0.1);
        let target = self.count as f32 - 1.0 - self.back;
        while time > 0.0 {
            let step = time.min(STEP);
            self.speed += (PULL * (target - self.position) - BRAKE * self.speed) * step;
            self.position += self.speed * step;
            time -= step;
        }
        if (target - self.position).abs() < 1e-3 && self.speed.abs() < 1e-2 {
            (self.position, self.speed) = (target, 0.0);
        }
    }
}

fn draw_card(activity: &Activity, width: i32, scale: f32) -> Rc<Mask> {
    // Finer than the screen, because the drum distorts it.
    let mut label = Label::new(width, CARD_HEIGHT, scale.max(2.25));
    let middle = |height: i32| (CARD_HEIGHT - height) / 2;
    label.icon(Point { x: MARGIN, y: middle(ICON_SIZE) }, activity.icon, 1.0);
    let x = MARGIN + ICON_SIZE + ICON_GAP;
    let letters = ((width - x) / CHAR_WIDTH).max(0) as usize;
    let text: String = activity.short.chars().take(letters).collect();
    label.text(Point { x, y: middle(CHAR_HEIGHT) }, &text, 1.0);
    label.finish()
}

fn mix(from: Color, to: Color, part: f32) -> Color {
    [16, 8, 0].into_iter().fold(0, |mixed, shift| {
        let [from, to] = [from, to].map(|color| ((color >> shift) & 0xff) as f32);
        mixed | (((from + (to - from) * part).round() as u32) << shift)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::activity::Topic;
    use crate::icons;

    #[test]
    fn new_cards_turn_the_wheel_until_they_are_in_place() {
        let activities = Activities::default();
        let mut wheel = Wheel::new(activities.clone());
        let mut now = Instant::now();
        let mut wait = |wheel: &mut Wheel| {
            for _ in 0..300 {
                now += Duration::from_millis(16);
                wheel.update(230, 1.5, now);
            }
        };
        for n in 0..50 {
            activities.add(Topic::System, icons::CPU, format!("number {n}"), "");
        }
        wait(&mut wheel);
        assert_eq!((wheel.position, wheel.speed, wheel.cards.len()), (49.0, 0.0, KEPT));

        wheel.turn(-3);
        wait(&mut wheel);
        assert_eq!(wheel.position, 46.0);
        wheel.turn(-100);
        wait(&mut wheel);
        assert_eq!(wheel.position, 10.0);
        activities.add_visible(Topic::Ux, icons::CPU, "seen", "");
        wait(&mut wheel);
        assert_eq!(wheel.position, 10.0);
        activities.add(Topic::System, icons::CPU, "new", "");
        wait(&mut wheel);
        assert_eq!(wheel.position, 50.0);
    }
}
