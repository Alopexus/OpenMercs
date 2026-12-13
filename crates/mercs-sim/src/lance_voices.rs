//! What a lancemate actually says: the pilot voice table and who speaks it.
//!
//! **Recovered 2026-09-07, and it is not the `LANCE` table.**
//! [`crate::messages::LANCE`] is eleven authored records of the form
//! *«Point 2» reports target destroyed*, and this project had
//! `0x10010985(report, addressee)` posting one of them. It posts one for
//! **no** report at all: `0x100109E2` subtracts one from the report and
//! dispatches through a ten-entry table at `0x10010A7A`, seven arms of which
//! call `0x10010800(addressee, line)` and speak in the wingman's own voice,
//! one arm is empty, and only the **default** arm posts the `LANCE` pair.
//! The default arm is reached by reports `0`, `7` and `8`, and a complete
//! enumeration of the module's seven call sites — by disassembly and again
//! by a byte-level scan for the call encoding, with no function-pointer
//! reference anywhere in the file — shows that **no site ever passes one of
//! those three**. So `LANCE` and [`crate::messages::ADDRESSEE`] are authored
//! and wholly dead, and every word a wingman speaks comes from here.
//!
//! **A pilot is a voice, and a voice is 33 sets of eight lines.**
//! `0x1008C9C0` is 33 pointers, `0x60` apart and contiguous, each to eight
//! twelve-byte records — a `SNDS` resource and the words, the same shape as
//! every other table in [`crate::messages`]. The eight are one **role** each,
//! and the words say so: *Repear Online…*, *Acknowledged.*, *Its going
//! down.*, *Everything under control here.*, *On My way!*, *Damn it, I'm
//! outta here!*, *<laugh> YES!!!*, *I'LL SEE YOU IN HELL!!!!*. See [`Line`].
//!
//! **Which pilot speaks is authored in mission data**, and the field is
//! pinned: the eighth halfword of the spawn record's `+0x10` array — the
//! actor's `+0x16A`, `mercs_formats::bwd::ActorSpawnRecord::serialized_state`
//! slot 7, [`crate::ai::AiConfiguration::voice_index`]. `0x10008149` reads it
//! for an actor whose group is the local player's and passes it to
//! [`LanceVoices::assign`]; nothing else in the module reads either `+0x16A`
//! or the `+0x18A` it is widened into.
//!
//! **The corpus settles it twice.** All 469 shipped `GPS\0` records author
//! slot 7 as `0` — they are the AI's actors, in nobody's lance, and their
//! voice is never read. The player's own lance is built by the campaign
//! shell, which emits a spawn chunk per hired pilot carrying that pilot's
//! authored attribute block (`0x10052540`), and the archive's 32 hireable
//! pilot resources author slot 7 as **27 distinct values in `0..=30`** — one
//! per pilot, never out of the table's range. A lance-slot index, which is
//! what this project called the field, would have spanned `0..2`.
//!
//! **Two wingmen can speak, whatever the size of the lance.** The assignment
//! takes formation slots `1..=5` less `4`, the reader accepts addressees `0`,
//! `1`, `2` and `4`, and the pair overlap in `1` and `2` alone. Those are the
//! first two wingmen: the player stands at slot `0`, his group's first
//! appended spawn, because the leader branch that would move him to slot `4`
//! tests for actor class `2` or `8` — aircraft and dropships — and a Mech is
//! class `1`. The three authored `ADDRESSEE` records agree, naming exactly
//! *All points*, *Point 2* and *Point 3*.
//!
//! The five points and the alternation live in [`LanceVoices`]; the runtime
//! owns the triggers.

/// One line of one pilot's voice: the same twelve-byte record shape the rest
/// of the computer's tables use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoiceLine {
    /// The `SNDS` resource, one of the `STAR*` family.
    pub sound: i32,
    /// The words the message bar shows, joined head then tail when a line
    /// takes two voices.
    pub text: &'static str,
}

const fn line(sound: i32, text: &'static str) -> VoiceLine {
    VoiceLine { sound, text }
}

/// The eight lines a pilot has, in the order the records sit in.
///
/// The roles are read off the words rather than assumed, and the report
/// mapping in [`report_line`] keys straight onto them, which is the
/// independent check: report 5 *reports target destroyed* takes
/// [`Line::Kill`], report 6 *destroyed* takes [`Line::Death`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line {
    /// *Repear Online…* — the callsign, said when the pilot is addressed.
    CheckIn = 0,
    /// *Acknowledged.* — the other half of the [`Line::CheckIn`] alternation.
    Acknowledgement = 1,
    /// *Its going down.*
    Attacking = 2,
    /// *Everything under control here.*
    Defending = 3,
    /// *On My way!*
    Joining = 4,
    /// *Damn it, I'm outta here!*
    Fleeing = 5,
    /// *<laugh> YES!!!*
    Kill = 6,
    /// *I'LL SEE YOU IN HELL!!!!*
    Death = 7,
}

impl Line {
    /// The `line` argument `0x10010800` takes, which it bounds at `0..8`.
    #[must_use]
    pub fn from_legacy(value: i32) -> Option<Self> {
        Some(match value {
            0 => Self::CheckIn,
            1 => Self::Acknowledgement,
            2 => Self::Attacking,
            3 => Self::Defending,
            4 => Self::Joining,
            5 => Self::Fleeing,
            6 => Self::Kill,
            7 => Self::Death,
            _ => return None,
        })
    }
}

/// Lines per voice.
pub const LINES: usize = 8;

/// Voices in the table at `0x1008C9C0`.
///
/// **33, not 32.** The pointers run contiguously from `0x1008C9C0` to
/// `0x1008CA40` inclusive at a uniform `0x60` step, `0x1008CA40` being the
/// last of them and the point records starting immediately after it; the
/// assignment's own bound check is `voice < 33`; and the archive holds 33
/// `PILOT*` resources. Set 32 is the odd one out — it repeats set 31's
/// words, Tequila's, against clips that were never recorded, six of the eight
/// naming `SNDS` 236 — and it is what points 4 and 5 hold before anything
/// assigns them.
pub const VOICE_COUNT: usize = 33;

/// The 33 voice sets, `0x1008C9C0`.
///
/// **Five sets are the wrong pilot's clips and the archive proves it is a
/// defect.** Set 15 names set 11's run while `STAR16**` sits complete at
/// `SNDS` 483–490 — exactly the gap between set 14's run and set 16's, so the
/// table steps over its own block — and sets 25 to 28 all name set 24's.
/// Three further lines are substituted with set 18's last (`SNDS` 514). This
/// is reproduced as authored: the collisions are reachable, because five of
/// the archive's hireable pilots select one of the duplicating sets.
pub const VOICES: [[VoiceLine; LINES]; VOICE_COUNT] = [
    // 0, Repear Online...
    [
        line(365, "Repear Online..."),
        line(364, "Acknowledged."),
        line(363, "Its going down."),
        line(366, "Everything under control here."),
        line(367, "On My way!"),
        line(368, "Damn it, I'm outta here!"),
        line(369, "<laugh> YES!!!"),
        line(370, "I'LL SEE YOU IN HELL!!!!"),
    ],
    // 1, Crash here
    [
        line(371, "Crash here"),
        line(372, "What can I do for ya?"),
        line(373, "In my sights."),
        line(374, "No Problem."),
        line(375, "I'll be right there."),
        line(376, "Whoa-See ya later!"),
        line(377, "Scratch one bogey."),
        line(378, "End of the line!"),
    ],
    // 2, Demon Reporting
    [
        line(379, "Demon Reporting"),
        line(380, "Yes?"),
        line(381, "Eliminating the target."),
        line(382, "Protecting the target"),
        line(383, "Joining."),
        line(384, "Not even I can save you now."),
        line(385, "Target finalized."),
        line(386, "Ejecting. I'm down."),
    ],
    // 3, Undertaker here.
    [
        line(387, "Undertaker here."),
        line(388, "Yes sir."),
        line(389, "Closing on contact sir."),
        line(390, "He's covered sir."),
        line(391, "Roger, forming up."),
        line(392, "I'm pulling back sir."),
        line(393, "One Enemy down."),
        line(394, "<scream>"),
    ],
    // 4, yeah, Tusk here.
    [
        line(395, "yeah, Tusk here."),
        line(396, "All right, already!"),
        line(397, "He is mine!"),
        line(398, "I'm on it!"),
        line(399, "On my way.."),
        line(400, "Hah! See ya!"),
        line(401, "He's toast!"),
        line(402, "Oh ssshhhhi<squelch>!!!!"),
    ],
    // 5, Burn-Man here
    [
        line(403, "Burn-Man here"),
        line(404, "Roger"),
        line(405, "He's as good as dead."),
        line(406, "Got'em covered."),
        line(407, "Right behind you."),
        line(408, "Pulling back."),
        line(409, "Burned him!"),
        line(410, "<angry scream>"),
    ],
    // 6, Ya, Mr. HAPPY here.
    [
        line(411, "Ya, Mr. HAPPY here."),
        line(412, "A-OK"),
        line(413, "They drew first blood."),
        line(414, "Give me a real job."),
        line(415, "Joining."),
        line(416, "RUN!!!"),
        line(417, "Tell zour make-ah I sed Hi!"),
        line(418, "AAAGGGHHHHH!!!!"),
    ],
    // 7, Lobo here.
    [
        line(419, "Lobo here."),
        line(420, "Whatcha want?"),
        line(421, "Preparing to Frag."),
        line(422, "Nobody gets thru"),
        line(423, "Getting in line."),
        line(424, "Bye Bye"),
        line(425, "Another Trophy"),
        line(426, "They got me..."),
    ],
    // 8, Head-Shot here.
    [
        line(427, "Head-Shot here."),
        line(428, "Locked and ready?"),
        line(429, "One kill, coming up.."),
        line(430, "If that's what you want."),
        line(431, "Roger, coming back."),
        line(432, "Too much fire, I gotta blow."),
        line(433, "That's one for me!"),
        line(434, "<scream>"),
    ],
    // 9, Ghengis here.
    [
        line(435, "Ghengis here."),
        line(436, "Sir, yes SIR!"),
        line(437, "Closing on target."),
        line(438, "I'll cover him."),
        line(439, "Forming up sir."),
        line(440, "In full retreat sir."),
        line(441, "Enemy destroyed sir."),
        line(442, "Status critical, ejecting."),
    ],
    // 10, chuckles here.
    [
        line(443, "chuckles here."),
        line(444, "What?!"),
        line(445, "I got him."),
        line(446, "He's covered."),
        line(447, "Rejoining formation."),
        line(448, "I'm out of here."),
        line(449, "Target zeroed."),
        line(450, "<growling, angry scream>"),
    ],
    // 11, Death-Angel here.
    [
        line(451, "Death-Angel here."),
        line(452, "OK OK but it sounds dangerous"),
        line(453, "Um, OK but it'll kill me."),
        line(454, "I'll do it, just let them have it"),
        line(455, "We're all gonna die."),
        line(456, "Its not worth it!"),
        line(457, "I got im! I can't believe it!"),
        line(458, " This isn't good!!!"),
    ],
    // 12, Puppy here.
    [
        line(459, "Puppy here."),
        line(460, "Yeah?"),
        line(461, "All right then."),
        line(462, "Okay!"),
        line(463, "Be right there"),
        line(464, "Ooohhhh, I'm gone!"),
        line(465, "That's a kill"),
        line(466, "<scream>"),
    ],
    // 13, The Sandman awaits.
    [
        line(467, "The Sandman awaits."),
        line(468, "Hmm?"),
        line(469, "I will bring im sleep."),
        line(470, "None shall pass."),
        line(471, "Fine."),
        line(472, "I need my rest."),
        line(473, "Make your sleep be peaceful"),
        line(474, "Ah, sweet sister death."),
    ],
    // 14, Kid here
    [
        line(475, "Kid here"),
        line(476, "Kid, Checking in."),
        line(477, "Lock and Load"),
        line(478, "I've got your back sir"),
        line(479, "Roger, falling in."),
        line(480, "Pots too rich for me"),
        line(481, "Nails are in the coffin"),
        line(482, "<scream>"),
    ],
    // 15, Havoc here.
    [
        line(451, "Havoc here."),
        line(452, "You got it."),
        line(453, "They will rue the day!"),
        line(454, "All right all right defending subject"),
        line(455, "Right behind ya"),
        line(456, "I don't like this...retreating!"),
        line(457, "Scratch one, baby!"),
        line(458, "Heat critical, gotta eject!!!"),
    ],
    // 16, Snake-Charmer here.
    [
        line(491, "Snake-Charmer here."),
        line(492, "I hear ya."),
        line(493, "He's mine."),
        line(494, "I got it."),
        line(495, "I'm there."),
        line(496, "Later."),
        line(497, "Piece'o cake"),
        line(498, "I'm screwed"),
    ],
    // 17, Scarface ready.
    [
        line(499, "Scarface ready."),
        line(500, "Yes sir.."),
        line(501, "Locked on and closing on target."),
        line(502, "Roger, defending."),
        line(503, "Roger, returning to formation."),
        line(504, "Scarface here, I'm pulling back."),
        line(505, "Enemy contact destroyed."),
        line(506, "Power critical, ejecting!"),
    ],
    // 18, HoffMUNCH here.
    [
        line(507, "HoffMUNCH here."),
        line(508, "Yes sir."),
        line(509, "Munch here, attacking your target."),
        line(510, "Munch here, defending your target."),
        line(511, "Forming up sir."),
        line(512, "Roger, Munch, pulling back."),
        line(513, "Munch here, enemy destroyed."),
        line(514, "Ejecting <static>"),
    ],
    // 19, Kobiyashi ready.
    [
        line(515, "Kobiyashi ready."),
        line(516, "Hai."),
        line(517, "Ryokai, attacking."),
        line(518, "Ryokai, defending."),
        line(519, "Yes sir, forming up."),
        line(520, "Yes sir, Black Sam, falling back."),
        line(521, "Enemy eliminated sir."),
        line(514, "Ejecting <static>"),
    ],
    // 20, Ice Dancer here.
    [
        line(522, "Ice Dancer here."),
        line(523, "Ready commander."),
        line(524, "Yes sir, attacking your target."),
        line(525, "Yes sir, defending your target."),
        line(526, "Joining formation sir."),
        line(527, "Retreating sir."),
        line(528, "Target destroyed sir."),
        line(529, "Ejecting sir."),
    ],
    // 21, Widow responding.
    [
        line(530, "Widow responding."),
        line(531, "Sir, yes sir."),
        line(532, "Engaging enemy contact."),
        line(533, "Moving to cover target."),
        line(534, "Roger, rejoining formation."),
        line(535, "Retreating sir."),
        line(536, "Target destroyed."),
        line(537, "Situation critical, ejecting."),
    ],
    // 22, Nightmare here.
    [
        line(538, "Nightmare here."),
        line(539, "Ready and waiting."),
        line(540, "He's all mine."),
        line(541, "If I must."),
        line(542, "formation? What for? All-right, hangon."),
        line(543, "I'm history. See ya!"),
        line(544, "Nailed him!"),
        line(545, "<angry scream>"),
    ],
    // 23, Dark Angel here.
    [
        line(546, "Dark Angel here."),
        line(547, "Ready sir."),
        line(548, "He's as good as dead sir."),
        line(549, "Covered sir."),
        line(550, "Joining formation sir."),
        line(551, "Dark angel withdrawing sir."),
        line(552, "Enemy down."),
        line(553, "<angry howl>"),
    ],
    // 24, Cross-bones here.
    [
        line(554, "Cross-bones here."),
        line(555, "Yo."),
        line(556, "Die, like the dog you are!"),
        line(557, "Defending, got it."),
        line(558, "O.K., right behind you."),
        line(559, "I'm gone."),
        line(560, "The feeble one is dead."),
        line(514, "Ejecting <static>"),
    ],
    // 25, Cross-bones here.
    [
        line(554, "Cross-bones here."),
        line(555, "Yo."),
        line(556, "Die, like the dog you are!"),
        line(557, "Defending, got it."),
        line(558, "O.K., right behind you."),
        line(559, "I'm gone."),
        line(560, "The feeble one is dead."),
        line(514, "Ejecting <static>"),
    ],
    // 26, Cross-bones here.
    [
        line(554, "Cross-bones here."),
        line(555, "Yo."),
        line(556, "Die, like the dog you are!"),
        line(557, "Defending, got it."),
        line(558, "O.K., right behind you."),
        line(559, "I'm gone."),
        line(560, "The feeble one is dead."),
        line(514, "Ejecting <static>"),
    ],
    // 27, Cross-bones here.
    [
        line(554, "Cross-bones here."),
        line(555, "Yo."),
        line(556, "Die, like the dog you are!"),
        line(557, "Defending, got it."),
        line(558, "O.K., right behind you."),
        line(559, "I'm gone."),
        line(560, "The feeble one is dead."),
        line(514, "Ejecting <static>"),
    ],
    // 28, Cross-bones here.
    [
        line(554, "Cross-bones here."),
        line(555, "Yo."),
        line(556, "Die, like the dog you are!"),
        line(557, "Defending, got it."),
        line(558, "O.K., right behind you."),
        line(559, "I'm gone."),
        line(560, "The feeble one is dead."),
        line(514, "Ejecting <static>"),
    ],
    // 29, Deathjester here.
    [
        line(561, "Deathjester here."),
        line(562, "armed and ready sir."),
        line(563, "Yes sir! Closing on target!"),
        line(564, "All right, defending your target."),
        line(565, "Huh? Oh. Rejoining formation."),
        line(566, "Pull back!? Yes sir."),
        line(567, "Nailed him! One enemy down!"),
        line(568, "<scream>"),
    ],
    // 30, Fox Fire reporting
    [
        line(569, "Fox Fire reporting"),
        line(570, "With ya baby!"),
        line(571, "Ready for battle!"),
        line(572, "They won't get within 10 clicks"),
        line(573, "I've got your back."),
        line(514, "Ejecting <static>"),
        line(574, "He's Dust!"),
        line(575, "I'll meet ya in the next world."),
    ],
    // 31, Tequila ready sir!
    [
        line(576, "Tequila ready sir!"),
        line(577, "Yes sir!"),
        line(578, "I'll get him!"),
        line(579, "Defend?  Oh, all-right."),
        line(580, "Tequila, rejoining formation."),
        line(581, "I'm out of here."),
        line(582, "And he's down!"),
        line(583, "<horrified scream>"),
    ],
    // 32, Tequila ready sir!
    [
        line(236, "Tequila ready sir!"),
        line(236, "Yes sir!"),
        line(236, "I'll get him!"),
        line(236, "Defend?  Oh, all-right."),
        line(236, "Tequila, rejoining formation."),
        line(236, "I'm out of here."),
        line(216, "And he's down!"),
        line(402, "<horrified scream>"),
    ],
];

/// The five point records at `0x1008CA48`, indexed by the addressee less one.
///
/// The assignment writes `0x1008CA48 + (slot - 1) * 8` and the readers index
/// `0x1008CA40 + addressee * 8`, which is the same word. The two disagree
/// about which of the five are live — see [`LanceVoices::assign`] and
/// [`LanceVoices::speak`] — and that disagreement is the original's.
pub const POINTS: usize = 5;

/// A point's stored voice and its alternation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Point {
    /// The voice index, or `-1` for a point that has none. A negative voice
    /// is silent; nothing bounds it from above on the reading side.
    voice: i32,
    /// The half of the check-in alternation this point will speak next.
    alternate: bool,
}

/// The lance's voices: which pilot stands in each point, and where each
/// point's check-in alternation has got to.
///
/// **The initial values are authored `.data` and two of them are not `-1`.**
/// Points 1, 2 and 3 open silent; points 4 and 5 open holding voice 32.
/// Point 4 is the group's **leader** — [`LanceVoices::assign`] refuses it — so
/// a leader, addressed, answers in set 32's voice for the life of the mission.
/// See [`LEADER_SLOT`]: it is not the player, and no shipped scene seats
/// anyone there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LanceVoices {
    points: [Point; POINTS],
}

impl Default for LanceVoices {
    fn default() -> Self {
        Self::new()
    }
}

/// The voice points 4 and 5 hold before anything assigns them.
pub const INITIAL_VOICE: i32 = 32;

impl LanceVoices {
    /// The five points as `.data` leaves them.
    #[must_use]
    pub const fn new() -> Self {
        const SILENT: Point = Point {
            voice: -1,
            alternate: false,
        };
        const OPENING: Point = Point {
            voice: INITIAL_VOICE,
            alternate: false,
        };
        Self {
            points: [SILENT, SILENT, SILENT, OPENING, OPENING],
        }
    }

    /// **Give a formation slot a pilot's voice**, `0x10010B36(slot, voice)`.
    ///
    /// Its one caller `0x10008149` reaches it from the spawn path's AI
    /// configuration, for an actor whose group index equals the local
    /// player's, with the actor's formation slot (`+0x0C`) and the voice
    /// index the record authored.
    ///
    /// Three refusals, all the original's:
    ///
    /// - the slot must be `1..=5`, so a slot `0` member never gets a voice at
    ///   all — and that member is **the player**, who is his group's first
    ///   appended spawn. This is the refusal that keeps the player from
    ///   answering himself, and it is the one an earlier reading here put on
    ///   slot 4;
    /// - the slot must not be `4`, the group's [`LEADER_SLOT`];
    /// - the voice must be `0..33`.
    ///
    /// Returns whether the assignment landed.
    pub fn assign(&mut self, slot: i32, voice: i32) -> bool {
        let point = slot - 1;
        if !(0..POINTS as i32).contains(&point) {
            return false;
        }
        if slot == LEADER_SLOT {
            return false;
        }
        if !(0..VOICE_COUNT as i32).contains(&voice) {
            return false;
        }
        self.points[point as usize].voice = voice;
        true
    }

    /// **What an addressee says**, `0x10010800(addressee, line)`.
    ///
    /// The addressee is a formation slot, and the reader accepts `0`, `1`,
    /// `2` and `4` and nothing else. `0` is *all points* and takes **two**
    /// voices — point 1's as the head and point 2's as the tail — so both
    /// wingmen answer inside one line.
    ///
    /// **`Line::CheckIn` alternates.** Asked for the check-in, a point
    /// speaks its callsign and its acknowledgement in turn, on a per-point
    /// toggle; every other line is spoken as asked. The head and the tail of
    /// *all points* toggle independently, which is their own points' state.
    ///
    /// A point holding a negative voice is silent, and `speak` returns
    /// whatever survives — nothing, one line, or two.
    pub fn speak(&mut self, addressee: i32, line: Line) -> Vec<VoiceLine> {
        if !ADDRESSEES.contains(&addressee) {
            return Vec::new();
        }
        if addressee == ALL_POINTS {
            let head = self.point_line(0, line);
            let tail = self.point_line(1, line);
            return head.into_iter().chain(tail).collect();
        }
        self.point_line((addressee - 1) as usize, line)
            .into_iter()
            .collect()
    }

    /// One point's line, with the check-in's alternation spent.
    fn point_line(&mut self, point: usize, line: Line) -> Option<VoiceLine> {
        let voice = self.points[point].voice;
        if voice < 0 {
            return None;
        }
        let index = if matches!(line, Line::CheckIn) {
            let taken = usize::from(self.points[point].alternate);
            self.points[point].alternate = !self.points[point].alternate;
            taken
        } else {
            line as usize
        };
        VOICES.get(voice as usize).map(|set| set[index])
    }

    /// The voice a point holds, for a caller that wants to show it.
    #[must_use]
    pub fn voice_of(&self, addressee: i32) -> Option<i32> {
        let point = addressee - 1;
        if !(0..POINTS as i32).contains(&point) {
            return None;
        }
        Some(self.points[point as usize].voice)
    }
}

/// The formation slot the group handler's leader branch writes, which the
/// assignment refuses and the reader accepts.
///
/// **Not the player's.** The branch tests the actor's raw class for `2` or
/// `8` — aircraft and dropships — so a player flying a Mech, class `1`,
/// takes the ordinary branch and lands on slot `0` as his group's first
/// appended spawn. The leader branch fires in **0 of the archive's 108
/// scenes**, so nothing shipped ever stands here and the `32` this point
/// opens at is never spoken.
pub const LEADER_SLOT: i32 = 4;

/// *All points*, which takes two voices.
pub const ALL_POINTS: i32 = 0;

/// The addressees `0x10010800` accepts.
///
/// **Four of the five points can be addressed and only two of them can be
/// assigned**, and the two sets overlap in `1` and `2` alone — which are
/// exactly the first two wingmen, the player standing at slot `0`. The three
/// authored `ADDRESSEE` records name them: *All points*, *Point 2*, *Point
/// 3*.
///
/// Slots `3` and `5` are written by the assignment and read by nobody, so a
/// **third** wingman is mute; slot `4` is read and written by nobody. Both
/// are defects of the original and both are reproduced, because refusing to
/// reproduce them would mean inventing which of the two mismatched ranges was
/// meant.
pub const ADDRESSEES: [i32; 4] = [ALL_POINTS, 1, 2, LEADER_SLOT];

/// Where a report goes, `0x100109E2`'s ten-entry table at `0x10010A7A`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// The report speaks one of the addressee's own lines.
    Voice(Line),
    /// The arm is compiled empty: report 10, *reports task complete.
    /// Rejoining formation*, says nothing at all.
    Silent,
    /// The default arm, which posts `ADDRESSEE[addressee]` with
    /// `LANCE[report]` behind it. Reports `0`, `7` and `8` reach it and
    /// **nothing in the module passes any of the three**, so this route is
    /// unreachable and the two tables it reads are dead.
    UnreachablePair,
}

/// The eleven reports `0x10010985` accepts, and what each one does.
///
/// The mapping is the check on [`Line`]'s roles: *attacking your target*
/// takes the attacking line, *joining formation* the joining line,
/// *patrolling your target* the defending line, *running awayyyyyy* the
/// fleeing line, *reports target destroyed* the kill line, *destroyed* the
/// death line, and *reports system shutdown* the acknowledgement.
#[must_use]
pub fn report_line(report: i32) -> Option<Route> {
    Some(match report {
        0 => Route::UnreachablePair,
        1 => Route::Voice(Line::Attacking),
        2 => Route::Voice(Line::Joining),
        3 => Route::Voice(Line::Defending),
        4 => Route::Voice(Line::Fleeing),
        5 => Route::Voice(Line::Kill),
        6 => Route::Voice(Line::Death),
        7 | 8 => Route::UnreachablePair,
        9 => Route::Voice(Line::Acknowledgement),
        10 => Route::Silent,
        _ => return None,
    })
}

/// **Join what [`LanceVoices::speak`] returned into one line of text.**
///
/// The committer `0x1000FEC0(head, tail, -1)` is the one the computer's own
/// messages use, and it joins the same way: no separator when the head
/// already ends in one. *All points* is the only caller that ever has a tail.
#[must_use]
pub fn join(said: &[VoiceLine]) -> String {
    let mut words = String::new();
    for line in said {
        if !words.is_empty() && !words.ends_with(' ') {
            words.push(' ');
        }
        words.push_str(line.text);
    }
    words
}

/// The report a lancemate's own destruction posts, `0x100364F8`.
pub const REPORT_DESTROYED: i32 = 6;

/// The report the `TargetLost` condition posts on success, `0x10009CAD`.
pub const REPORT_TARGET_DESTROYED: i32 = 5;

#[cfg(test)]
mod tests {
    use super::*;

    /// The table's size is the finding this module corrects, so it is pinned
    /// from both ends: 33 sets and the assignment's own bound.
    #[test]
    fn the_table_holds_thirty_three_voices() {
        assert_eq!(VOICES.len(), VOICE_COUNT);
        assert_eq!(VOICE_COUNT, 33);
        let mut voices = LanceVoices::new();
        assert!(voices.assign(1, 32), "the last voice is assignable");
        assert!(!voices.assign(1, 33), "one past it is not");
        assert!(!voices.assign(1, -1), "and neither is a negative");
    }

    /// The three refusals, and the one that matters is slot `0`: that is the
    /// **player**, his group's first appended spawn.
    #[test]
    fn the_assignment_refuses_the_player_and_the_leader() {
        let mut voices = LanceVoices::new();
        assert!(!voices.assign(0, 3), "the player has no voice of his own");
        assert!(voices.assign(1, 3), "Point 2");
        assert!(voices.assign(2, 4), "Point 3");
        assert!(voices.assign(3, 5), "written, and read by nobody");
        assert!(!voices.assign(LEADER_SLOT, 6), "the group's leader");
        assert!(voices.assign(5, 7), "written, and read by nobody");
        assert!(!voices.assign(6, 8));
    }

    /// **The leader's slot keeps voice 32 whatever happens**, because `.data`
    /// opens it there and the assignment will not touch it.
    #[test]
    fn the_leaders_slot_keeps_the_opening_voice() {
        let mut voices = LanceVoices::new();
        voices.assign(LEADER_SLOT, 0);
        assert_eq!(voices.voice_of(LEADER_SLOT), Some(INITIAL_VOICE));
        let said = voices.speak(LEADER_SLOT, Line::Kill);
        assert_eq!(said.len(), 1);
        assert_eq!(said[0], VOICES[INITIAL_VOICE as usize][Line::Kill as usize]);
    }

    /// The two mismatched ranges, stated as a test because the mismatch is
    /// the behaviour: slots 3 and 5 hold a voice that nothing can ask for.
    #[test]
    fn a_written_point_that_cannot_be_addressed_is_silent() {
        let mut voices = LanceVoices::new();
        assert!(voices.assign(3, 9));
        assert_eq!(voices.voice_of(3), Some(9));
        assert!(voices.speak(3, Line::Kill).is_empty(), "not an addressee");
        assert!(voices.speak(5, Line::Kill).is_empty());
    }

    /// *All points* is two wingmen in one line, head then tail.
    #[test]
    fn all_points_takes_two_voices() {
        let mut voices = LanceVoices::new();
        voices.assign(1, 0);
        voices.assign(2, 1);
        let said = voices.speak(ALL_POINTS, Line::Attacking);
        assert_eq!(said.len(), 2);
        assert_eq!(said[0], VOICES[0][Line::Attacking as usize]);
        assert_eq!(said[1], VOICES[1][Line::Attacking as usize]);
    }

    /// A silent point drops out of *all points* rather than silencing it.
    #[test]
    fn all_points_speaks_with_whichever_half_has_a_voice() {
        let mut voices = LanceVoices::new();
        voices.assign(2, 1);
        let said = voices.speak(ALL_POINTS, Line::Joining);
        assert_eq!(said.len(), 1);
        assert_eq!(said[0], VOICES[1][Line::Joining as usize]);
    }

    /// **The check-in alternates and nothing else does**, per point.
    #[test]
    fn the_check_in_alternates_with_the_acknowledgement() {
        let mut voices = LanceVoices::new();
        voices.assign(1, 2);
        let first = voices.speak(1, Line::CheckIn);
        let second = voices.speak(1, Line::CheckIn);
        let third = voices.speak(1, Line::CheckIn);
        assert_eq!(first[0], VOICES[2][Line::CheckIn as usize]);
        assert_eq!(second[0], VOICES[2][Line::Acknowledgement as usize]);
        assert_eq!(third[0], VOICES[2][Line::CheckIn as usize]);

        let kill = voices.speak(1, Line::Kill);
        let again = voices.speak(1, Line::Kill);
        assert_eq!(kill, again, "only the check-in alternates");
    }

    /// The two points of *all points* toggle on their own.
    #[test]
    fn each_point_keeps_its_own_alternation() {
        let mut voices = LanceVoices::new();
        voices.assign(1, 0);
        voices.assign(2, 1);
        voices.speak(1, Line::CheckIn);
        let said = voices.speak(ALL_POINTS, Line::CheckIn);
        assert_eq!(said[0], VOICES[0][Line::Acknowledgement as usize]);
        assert_eq!(said[1], VOICES[1][Line::CheckIn as usize]);
    }

    /// The report map, and the three that reach the dead arm.
    #[test]
    fn the_reports_key_onto_the_roles() {
        assert_eq!(report_line(1), Some(Route::Voice(Line::Attacking)));
        assert_eq!(report_line(2), Some(Route::Voice(Line::Joining)));
        assert_eq!(report_line(3), Some(Route::Voice(Line::Defending)));
        assert_eq!(report_line(4), Some(Route::Voice(Line::Fleeing)));
        assert_eq!(report_line(5), Some(Route::Voice(Line::Kill)));
        assert_eq!(report_line(6), Some(Route::Voice(Line::Death)));
        assert_eq!(report_line(9), Some(Route::Voice(Line::Acknowledgement)));
        assert_eq!(report_line(10), Some(Route::Silent));
        for dead in [0, 7, 8] {
            assert_eq!(report_line(dead), Some(Route::UnreachablePair));
        }
        assert_eq!(report_line(11), None);
        assert_eq!(report_line(-1), None);
    }

    /// **The five sets that speak with another pilot's clips**, which the
    /// archive settles as a defect and which shipped pilot records reach.
    /// Reproduced as authored.
    ///
    /// The two cases are not the same defect. Sets 25 to 28 are Cross-bones's
    /// record repeated, words and clips together. Set 15 is **Havoc's own
    /// words with Death-Angel's clips** — only the sound field was
    /// mis-authored, which is what makes `STAR16**` sitting unused at `SNDS`
    /// 483-490 a stepped-over block rather than a set nobody recorded.
    #[test]
    fn five_sets_speak_with_another_pilots_clips() {
        let clips = |set: usize| VOICES[set].map(|line| line.sound);
        assert_eq!(clips(15), clips(11), "STAR16 is stepped over");
        assert_ne!(VOICES[15][0].text, VOICES[11][0].text, "the words are his");
        for stolen in &VOICES[25..=28] {
            assert_eq!(*stolen, VOICES[24], "the whole record repeats");
        }
        let runs: std::collections::BTreeSet<[i32; LINES]> = (0..VOICE_COUNT).map(clips).collect();
        assert_eq!(runs.len(), 28, "33 sets, 28 distinct clip runs");
    }

    /// Set 32's clips were never recorded, and its words are set 31's.
    #[test]
    fn the_last_set_has_words_and_no_clips() {
        let set = VOICES[INITIAL_VOICE as usize];
        assert_eq!(set.iter().filter(|line| line.sound == 236).count(), 6);
        assert!(set.iter().all(|line| !line.text.is_empty()));
        assert_eq!(set[0].text, VOICES[31][0].text, "Tequila, twice");
    }
}
