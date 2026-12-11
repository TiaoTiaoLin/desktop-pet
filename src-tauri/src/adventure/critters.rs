//! Critters Mochi meets on its trips. One lives in each place; with the
//! right gear, snack or garden helper along, it becomes a friend for good
//! and helps a little on every trip after. Nothing is ever lost: a critter
//! that stays shy just leaves a hint for next time.

use serde::{Deserialize, Serialize};

#[allow(unused_imports)]
use super::*;

/// What wins a critter over (any one of its likes will do).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Likes {
    /// This gear equipped.
    Gear(&'static str),
    /// This treat taken along.
    Treat(Recipe),
    /// This garden helper along (packed, or a blooming sunflower).
    Packed(Kind),
    /// Meeting it after dark.
    Night,
}

/// How a friend helps on every trip after.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Bonus {
    /// This common treasure turns up twice as often.
    Treasure(&'static str),
    Seeds,
    Berries,
    /// A chance of one more find.
    Lucky,
    Rarer,
}

#[derive(Serialize)]
pub struct Critter {
    pub id: &'static str,
    pub name: &'static str,
    pub icon: &'static str,
    /// Where it lives (a place's English name).
    pub place: &'static str,
    #[serde(skip)]
    pub(super) likes: &'static [Likes],
    /// A clue to what it likes, once Mochi has seen it.
    pub hint: &'static str,
    #[serde(skip)]
    pub(super) bonus: Bonus,
    pub bonus_text: &'static str,
}

pub const CRITTERS: &[Critter] = &[
    Critter {
        id: "squirrel",
        name: "Busy squirrel",
        icon: "🐿️",
        place: "the mossy woods",
        likes: &[Likes::Gear("acorn_cap")],
        hint: "It keeps staring at Mochi's head. Something nutty to wear, maybe?",
        bonus: Bonus::Treasure("acorn"),
        bonus_text: "Acorns turn up twice as often.",
    },
    Critter {
        id: "frog",
        name: "Puddle frog",
        icon: "🐸",
        place: "a puddle as big as a lake",
        likes: &[Likes::Gear("bubble_wand")],
        hint: "It loves anything bubbly.",
        bonus: Bonus::Seeds,
        bonus_text: "Seeds turn up more often.",
    },
    Critter {
        id: "caterpillar",
        name: "Windowsill caterpillar",
        icon: "🐛",
        place: "the windowsill jungle",
        likes: &[Likes::Packed(Kind::Mint)],
        hint: "It sniffs the air for something fresh and minty.",
        bonus: Bonus::Berries,
        bonus_text: "Wild strawberries turn up more often.",
    },
    Critter {
        id: "butterfly",
        name: "Meadow butterfly",
        icon: "🦋",
        place: "a sleepy meadow",
        likes: &[Likes::Packed(Kind::Sunflower)],
        hint: "It flutters toward anything sunny and yellow.",
        bonus: Bonus::Berries,
        bonus_text: "Wild strawberries turn up more often.",
    },
    Critter {
        id: "snail",
        name: "Garden snail",
        icon: "🐌",
        place: "the far end of the garden",
        likes: &[Likes::Gear("leaf_shield")],
        hint: "It wishes it had a big leaf to hide under.",
        bonus: Bonus::Treasure("mushroom"),
        bonus_text: "Mushrooms turn up twice as often.",
    },
    Critter {
        id: "bunny",
        name: "Cloud-hill bunny",
        icon: "🐰",
        place: "a hill shaped like a cloud",
        likes: &[Likes::Treat(Recipe::BlueberryPie)],
        hint: "Its nose twitches at the thought of something sweet and blue.",
        bonus: Bonus::Lucky,
        bonus_text: "Sometimes one more find.",
    },
    Critter {
        id: "mouse",
        name: "Teapot mouse",
        icon: "🐭",
        place: "the old teapot cave",
        likes: &[Likes::Treat(Recipe::AcornCake)],
        hint: "It can smell cake from the other end of the cave.",
        bonus: Bonus::Treasure("button"),
        bonus_text: "Buttons turn up twice as often.",
    },
    Critter {
        id: "bee",
        name: "Dandelion bee",
        icon: "🐝",
        place: "the dandelion fields",
        likes: &[Likes::Gear("berry_basket")],
        hint: "It's looking for a basket to share its finds with.",
        bonus: Bonus::Berries,
        bonus_text: "Wild strawberries turn up more often.",
    },
    Critter {
        id: "ladybug",
        name: "Spotty ladybug",
        icon: "🐞",
        place: "a mushroom village",
        likes: &[Likes::Gear("lucky_clover")],
        hint: "It says luck comes in fours. Leaves, maybe?",
        bonus: Bonus::Lucky,
        bonus_text: "Sometimes one more find.",
    },
    Critter {
        id: "crab",
        name: "Grumpy crab",
        icon: "🦀",
        place: "the creek of lost socks",
        likes: &[Likes::Gear("toy_hammer")],
        hint: "It snaps at everything, except a good squeak.",
        bonus: Bonus::Treasure("shell"),
        bonus_text: "Shells turn up twice as often.",
    },
    Critter {
        id: "bat",
        name: "Shy bat",
        icon: "🦇",
        place: "the crystal caves",
        likes: &[Likes::Gear("miners_helmet"), Likes::Gear("paper_lantern")],
        hint: "Even bats get lost in here. A little light would help.",
        bonus: Bonus::Rarer,
        bonus_text: "Rare finds a little more likely.",
    },
    Critter {
        id: "owl",
        name: "Golden owl",
        icon: "🦉",
        place: "the golden forest",
        likes: &[Likes::Night],
        hint: "It's fast asleep in the daytime.",
        bonus: Bonus::Treasure("feather"),
        bonus_text: "Feathers turn up twice as often.",
    },
    Critter {
        id: "duckling",
        name: "Lost duckling",
        icon: "🐤",
        place: "the moonlit pond",
        likes: &[Likes::Packed(Kind::Moonflower)],
        hint: "It follows anything that glows like the moon.",
        bonus: Bonus::Lucky,
        bonus_text: "Sometimes one more find.",
    },
    Critter {
        id: "hedgehog",
        name: "Gate hedgehog",
        icon: "🦔",
        place: "the locked garden gate",
        likes: &[Likes::Gear("compass")],
        hint: "It has lost its way home and needs something to point the way.",
        bonus: Bonus::Seeds,
        bonus_text: "Seeds turn up more often.",
    },
    Critter {
        id: "goat",
        name: "Mountain goat",
        icon: "🐐",
        place: "the mountain top",
        likes: &[Likes::Gear("explorers_hat")],
        hint: "It only trusts a proper explorer. Dress the part!",
        bonus: Bonus::Rarer,
        bonus_text: "Rare finds a little more likely.",
    },
    Critter {
        id: "sheep",
        name: "Cloud sheep",
        icon: "🐑",
        place: "the cloud island",
        likes: &[Likes::Treat(Recipe::PumpkinFeast)],
        hint: "Fluffy, round, and always hungry for a feast.",
        bonus: Bonus::Rarer,
        bonus_text: "Rare finds a little more likely.",
    },
];

/// Each lucky friend's chance of one more find on a trip.
pub(super) const LUCKY_CHANCE: f64 = 0.12;
/// How likely Mochi runs into a place's critter it hasn't befriended yet.
pub(super) const MEET_CHANCE: f64 = 0.5;
/// How likely a friend comes along for the walk otherwise.
pub(super) const COMPANION_CHANCE: f64 = 0.3;

pub fn critter_by_id(id: &str) -> Option<&'static Critter> {
    CRITTERS.iter().find(|c| c.id == id)
}

pub(super) fn critter_at(place: &str) -> Option<&'static Critter> {
    CRITTERS.iter().find(|c| c.place == place)
}

/// What Mochi had along on a trip, for winning a critter over.
pub(super) struct Along<'a> {
    pub gear: Vec<&'a str>,
    pub treats: &'a [Recipe],
    pub boosts: &'a [Kind],
    pub night: bool,
}

/// The first of the critter's likes Mochi had along, in words.
pub(super) fn won_over(critter: &Critter, along: &Along) -> Option<String> {
    let liked = critter.likes.iter().find_map(|like| match *like {
        Likes::Gear(id) if along.gear.contains(&id) => item_by_id(id).map(|i| format!("the {}", i.name.to_lowercase())),
        Likes::Treat(r) if along.treats.contains(&r) => Some(recipe_info(r).name.to_lowercase()),
        Likes::Packed(k) if along.boosts.contains(&k) => Some(format!("the {}", seed_info(k).name.to_lowercase())),
        Likes::Night if along.night => Some("a moonlit visit".into()),
        _ => None,
    });
    // Autumn grapes win anyone over.
    liked.or_else(|| along.boosts.contains(&Kind::Grapes).then(|| "the grapes".into()))
}

/// What all of Mochi's friends add up to on a trip.
#[derive(Default, Debug)]
pub(super) struct FriendBonus {
    /// Common treasures that turn up twice as often.
    pub treasures: Vec<&'static str>,
    pub seeds: u32,
    pub berries: u32,
    pub lucky: u32,
    pub rarer: u32,
}

impl FriendBonus {
    pub fn of<'a>(friends: impl IntoIterator<Item = &'a String>) -> FriendBonus {
        let mut b = FriendBonus::default();
        for c in friends.into_iter().filter_map(|id| critter_by_id(id)) {
            match c.bonus {
                Bonus::Treasure(t) => b.treasures.push(t),
                Bonus::Seeds => b.seeds += 1,
                Bonus::Berries => b.berries += 1,
                Bonus::Lucky => b.lucky += 1,
                Bonus::Rarer => b.rarer += 1,
            }
        }
        b
    }
}

/// A critter on a trip: met (and maybe befriended), or a friend along for the walk.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Meeting {
    pub id: String,
    /// Became friends on this trip.
    #[serde(default)]
    pub befriended: bool,
    /// Already a friend, along for the walk.
    #[serde(default)]
    pub companion: bool,
}

impl Meeting {
    /// A line for the notice and the journal.
    pub fn line(&self, won_with: Option<&str>) -> String {
        let Some(c) = critter_by_id(&self.id) else { return String::new() };
        let name = c.name.to_lowercase();
        if self.companion {
            format!("{} Mochi's friend the {name} came along for the walk.", c.icon)
        } else if self.befriended {
            match won_with {
                Some(w) => format!("{} A new friend: the {name}! It loved {w}.", c.icon),
                None => format!("{} A new friend: the {name}!", c.icon),
            }
        } else {
            format!("{} A {name} peeked out, but stayed shy. {}", c.icon, c.hint)
        }
    }

    /// For the AI's story.
    pub fn story(&self) -> String {
        let Some(c) = critter_by_id(&self.id) else { return String::new() };
        let name = c.name.to_lowercase();
        if self.companion {
            format!("Your friend the {name} came along on this walk with you.")
        } else if self.befriended {
            format!("You met a {name} and became friends.")
        } else {
            format!("You spotted a shy {name}, but it hid before you could make friends. ({})", c.hint)
        }
    }
}
