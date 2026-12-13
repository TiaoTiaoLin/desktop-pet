import { Fragment, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { WeaponIcon } from "./Weapon";
import { HatIcon } from "./Hat";
import { CharmIcon } from "./Charm";
import MochiPortrait from "./MochiPortrait";
import { Icon, type IconName } from "./Icons";
import { CritterArt } from "./Critters";
import { lowFpsAnimations } from "./lowFps";
import type { Kind } from "./HeldItem";
import { useToday, type Holiday, type Season } from "./season";
import { Room, isNight, type HomeLook, type Spot } from "./Home";
import "./Memories.css";
import "./Journal.css";

type Slot = "weapon" | "charm" | "hat";
type Perk = "none" | "extra_find" | "more_berries" | "rarer";
type Item = { id: string; slot: Slot; name: string; icon: string; power: number; perk: Perk; note: string; level: number };
type When = { kind: "always" } | { kind: "season"; of: Season } | { kind: "holiday"; of: Holiday };
type Find = { id: string; name: string; icon: string; rare: boolean; when: When; count: number };
type Ware = { id: string; name: string; icon: string; note: string; common: number; rare: number; gone: string | null };
type Shop = { here: boolean; back_in: number; wares: Ware[] };
type Need = { icon: string; name: string; need: number; have: number };
type How =
  | { kind: "start" }
  | { kind: "craft"; needs: Need[]; ready: boolean }
  | { kind: "shelby"; common: number; rare: number }
  | { kind: "keepsake"; needs: Need[]; ready: boolean };
type Furniture = { id: string; name: string; icon: string; spot: Spot; note: string; owned: boolean; how: How };
type HomeView = { spots: { spot: Spot; placed: string | null; optional: boolean }[]; furniture: Furniture[]; look: HomeLook };
type Loot =
  | { kind: "treasure"; id: string }
  | { kind: "gear"; id: string; level: number }
  | { kind: "berries"; count: number }
  | { kind: "seed"; seed: Kind };
type Entry = {
  at: number;
  minutes: number;
  place: string;
  story: string;
  loot: Loot[];
  power: number;
  boosts: Kind[];
  unlocks: string[];
  lucky: boolean;
  treats: Recipe[];
  rare?: number;
  meeting?: Meeting | null;
  traveller?: Encounter | null;
};
type Meeting = { id: string; befriended: boolean; companion: boolean };
/** A traveller moment on a trip. */
type Encounter = {
  id: string;
  name: string;
  /** Its kind, for the drawing; empty in older saves. */
  folk?: string;
  icon: string;
  event: "arrive" | "help" | "ask" | "thanks" | "chat" | "farewell";
  line: string;
  news: string;
};
type Traveller = {
  id: string;
  name: string;
  folk: string;
  icon: string;
  noun: string;
  personality: string;
  life: string;
  met: number;
  news: string | null;
  ask: { treasure: string; icon: string; words: string; count: number; spare: number } | null;
  /** Mochi gave it something; it'll come back to say thanks. */
  thanking: boolean;
};
type Farewell = { name: string; folk: string; icon: string; line: string; at: number };
type Critter = {
  id: string;
  name: string;
  icon: string;
  place: string;
  hint: string;
  bonus_text: string;
  friend: boolean;
  seen: boolean;
  place_known: boolean;
  /** Visiting the garden today. */
  visiting: boolean;
};
type TripCritter = { id: string; name: string; icon: string; companion: boolean };
type Place = { key: string; name: string; treasure: string | null; needs_power: number | null; unlocked: boolean; good_for: string };
type Odds = { rare: number; gear: number; gear_cap: number; next_gear: [number, number] | null };
type SeedInfo = { kind: Kind; name: string; icon: string; found: boolean; rare: boolean; benefit: string; season: Season | null };
type GrowingPlant = {
  id: number;
  kind: Kind;
  stage: "seed" | "sprout" | "bush" | "flower" | "fruit";
  fruits: number;
  open: boolean;
  dormant: boolean;
};
type Trip = { kind: "focus" | "explore"; started_at: number; ends_at: number; place: string; critter: TripCritter | null };
type View = {
  power: number;
  gear_power: number;
  mood_power: number;
  weapon: string | null;
  charm: string | null;
  hat: string | null;
  owned: Item[];
  items_total: number;
  finds: Find[];
  journal: Entry[];
  trip: Trip | null;
  explore_minutes: number;
  max_level: number;
  sunflower_power: number;
  pack: Kind[];
  pack_limit: number;
  garden: GrowingPlant[];
  pouch: Kind[];
  seeds: SeedInfo[];
  places: Place[];
  badge: boolean;
  satchel: boolean;
  spare_common: number;
  spare_rare: number;
  polish_cost: number[];
  wish: Wish | null;
  pantry: [Kind, number, number][];
  treats: Recipe[];
  treat_limit: number;
  recipes: RecipeView[];
  odds: Odds;
  critters: Critter[];
  shop: Shop;
  home: HomeView;
  travellers: { roster: Traveller[]; farewells: Farewell[] };
};
type Recipe = "acorn_cake" | "forest_soup" | "blueberry_pie" | "pumpkin_feast" | "cookies";
type RecipeView = {
  recipe: Recipe;
  name: string;
  icon: string;
  treasures: [string, number][];
  produce: [Kind, number][];
  effect: string;
  for_trip: boolean;
  known: boolean;
  blocked: string | null;
};
type Wish = { kind: "luck" } | { kind: "place"; treasure: string };

/** What each trip treat does. */
const TREATS: Partial<Record<Recipe, string>> = {
  acorn_cake: "+2 finds",
  blueberry_pie: "rarer finds",
  pumpkin_feast: "+3 finds, rarer",
};

/** What each garden helper does for a trip. */
const BOOSTS: Partial<Record<Kind, string>> = {
  mint: "+1 find",
  moonflower: "rarer finds",
  pumpkin: "+2 finds",
  sunflower: "+1 power",
  tulip: "a friend came along",
  grapes: "wins over shy critters",
};

/** A place's icon: its treasure's, or one of its own. */
function placeIcon(view: View, p: Place) {
  if (p.key === "summit") return "⛰";
  if (p.key === "clouds") return "☁";
  return view.finds.find((f) => f.id === p.treasure)?.icon ?? "🗺";
}

const PERKS: Record<Perk, string> = {
  none: "",
  extra_find: "+1 find every trip",
  more_berries: "More wild strawberries",
  rarer: "Rare finds more likely",
};

type Tab = "stories" | "finds" | "friends" | "gear" | "garden" | "home" | "kitchen" | "shop";
const TAB_IDS: Tab[] = ["stories", "finds", "friends", "gear", "garden", "home", "kitchen", "shop"];

/** A tab asked for in the window's address (a notice's "See wares"). */
function startTab(): Tab {
  const asked = new URLSearchParams(window.location.search).get("tab") as Tab | null;
  return asked && TAB_IDS.includes(asked) ? asked : "stories";
}

const HOLIDAY_NAMES: Record<Holiday, string> = {
  new_year: "New Year's Day",
  spring_festival: "the Spring Festival",
  halloween: "Halloween",
  christmas: "Christmas",
};

/** Mochi's adventures: where it went, what it found, and what it carries. */
export default function JournalView() {
  const [view, setView] = useState<View | null>(null);
  const [tab, setTab] = useState<Tab>(startTab);
  const [error, setError] = useState<string | null>(null);
  const today = useToday();
  useEffect(() => lowFpsAnimations(10, { endlessOnly: true, background: true }), []);

  useEffect(() => {
    invoke<View>("adventure_view").then(setView);
    const offs = [
      listen<View>("adventure-changed", (e) => setView(e.payload)),
      listen<Tab>("journal-tab", (e) => TAB_IDS.includes(e.payload) && setTab(e.payload)),
    ];
    return () => {
      offs.forEach((off) => off.then((f) => f()));
    };
  }, []);

  if (!view) return <main className="mem journal">Loading…</main>;

  async function run(cmd: string, args?: Record<string, unknown>) {
    setError(null);
    try {
      await invoke(cmd, args);
    } catch (e) {
      setError(String(e));
    }
  }

  const everyday = view.finds.filter((f) => f.when.kind === "always");
  const found = everyday.filter((f) => f.count > 0).length;
  const friends = view.critters.filter((c) => c.friend).length;
  const canGive = view.travellers.roster.some((t) => t.ask && t.ask.spare >= t.ask.count);

  return (
    <main className="mem journal">
      <header className="nb-cover">
        <MochiPortrait size={58} away={!!view.trip} />
        <div className="nb-title">
          <h1>Mochi's adventures</h1>
          <span className="meta">
            {today && (
              <span className="season-chip" title={`It's ${today.season}${today.holiday ? `, and today is ${HOLIDAY_NAMES[today.holiday]}` : ""}`}>
                {capitalize(today.season)}
                {today.holiday && ` · ${capitalize(HOLIDAY_NAMES[today.holiday].replace(/^the /, ""))}`}
              </span>
            )}
            {view.odds.rare}% of finds are rare · about {view.odds.gear}% are gear
          </span>
        </div>
        <span
          className="power"
          title={`Gear ${view.gear_power} + happy Mochi ${view.mood_power}${view.sunflower_power ? ` + sunflowers ${view.sunflower_power}` : ""}. Power only makes finds better: trips never fail, and nothing is lost while Mochi is away.`}
        >
          <span className="power-star">✦</span>
          <span className="power-num">{view.power}</span>
          <span className="power-label">power</span>
        </span>
      </header>

      <TripCard view={view} onExplore={() => run("adventure_explore")} onRecall={() => run("adventure_recall")} />
      <WishingWell view={view} onWish={(wish) => run("adventure_wish", { wish })} />
      {error && <p className="error">{error}</p>}

      <nav className="tabs" role="tablist">
        {(
          [
            ["stories", "book", "Stories", `${view.journal.length}`],
            ["finds", "gem", "Finds", `${found}/${everyday.length}`],
            ["friends", "paw", "Friends", `${friends}/${view.critters.length}`],
            ["gear", "sword", "Gear", `${view.owned.length}/${view.items_total}`],
            ["garden", "sprout", "Garden", `${view.garden.length}`],
            ["home", "house", "Home", `${view.home.furniture.filter((f) => f.owned).length}/${view.home.furniture.length}`],
            ["kitchen", "pot", "Kitchen", `${view.recipes.filter((r) => r.known).length}/${view.recipes.length}`],
            ["shop", "snail", "Shelby", view.shop.here ? "here!" : `in ${view.shop.back_in}d`],
          ] as const
        ).map(([id, icon, label, count]) => (
          <button
            key={id}
            role="tab"
            aria-selected={tab === id}
            className={`tab-${id}${tab === id ? " on" : ""}`}
            title={`${label} · ${count}`}
            onClick={() => setTab(id)}
          >
            <span className="tab-icon"><Icon name={icon} /></span>
            <span className="tab-label">{label}</span>
            <span className="tab-count">{count}</span>
            {id === "friends" && canGive && <span className="ready-dot" title="A traveller asked for something you can give" />}
          </button>
        ))}
      </nav>

      <div className={`page page-${tab}`}>
      {tab === "stories" && <Stories view={view} run={run} />}
      {tab === "finds" && <Finds view={view} />}
      {tab === "friends" && <Friends view={view} onGive={(id) => run("traveller_give", { id })} />}
      {tab === "gear" && (
        <Gear view={view} onEquip={(slot, id) => run("adventure_equip", { slot, id })} onPolish={(id) => run("adventure_polish", { id })} />
      )}
      {tab === "garden" && (
        <Garden
          view={view}
          onPullUp={(id) => run("garden_pull_up", { id })}
          onPlantNext={(kind) => run("garden_plant_next", { kind })}
        />
      )}
      {tab === "home" && <HomeTab view={view} season={today?.season ?? null} run={run} />}
      {tab === "kitchen" && <Kitchen view={view} onCook={(recipe) => run("adventure_cook", { recipe })} />}
      {tab === "shop" && <ShelbyShop view={view} onBuy={(id) => run("adventure_buy", { id })} />}
      </div>
    </main>
  );
}

const SPOTS: [Spot, IconName, string][] = [
  ["bed", "bed", "Bed"],
  ["lamp", "lamp", "Lamp"],
  ["rug", "rug", "Rug"],
  ["table", "table", "Table"],
  ["wall", "frame", "Wall"],
  ["window", "window", "Window"],
  ["corner", "plant", "Corner"],
];

/** Mochi's room: pick a spot (in the room or the row below it), then what goes there. */
function HomeTab({ view, season, run }: { view: View; season: Season | null; run: (cmd: string, args?: Record<string, unknown>) => void }) {
  const [night, setNight] = useState(isNight);
  const [spot, setSpot] = useState<Spot>("bed");
  const [hovered, setHovered] = useState<string | null>(null);
  useEffect(() => {
    const clock = setInterval(() => setNight(isNight()), 60_000);
    return () => clearInterval(clock);
  }, []);
  useEffect(() => setHovered(null), [spot]);

  const { home } = view;
  const ready = (f: Furniture) => !f.owned && "ready" in f.how && f.how.ready;
  const here = home.spots.find((s) => s.spot === spot)!;
  const pieces = home.furniture.filter((f) => f.spot === spot);
  const shown = pieces.find((f) => f.id === hovered) ?? pieces.find((f) => f.id === here.placed);
  const place = (id: string | null) => id !== here.placed && run("home_place", { spot, id });

  return (
    <>
      <Room look={home.look} season={season} night={night} selected={spot} onPick={setSpot} />
      <nav className="spot-tabs">
        {SPOTS.map(([id, icon, name]) => (
          <button key={id} className={id === spot ? "on" : ""} onClick={() => setSpot(id)} title={name}>
            <span className="spot-icon"><Icon name={icon} /></span>
            <span className="spot-label">{name}</span>
            {home.furniture.some((f) => f.spot === id && ready(f)) && <span className="ready-dot" title="Something's ready to make" />}
          </button>
        ))}
      </nav>
      <div className="tiles">
        {pieces.map((f) => (
          <div
            key={f.id}
            className={`tile${f.id === here.placed ? " placed" : ""}${f.owned ? " owned" : ""}`}
            onPointerEnter={() => setHovered(f.id)}
            onClick={() => f.owned && place(f.id)}
            title={f.owned && f.id !== here.placed ? `Use the ${f.name.toLowerCase()}` : undefined}
          >
            <span className="tile-icon">{f.icon}</span>
            <span className="tile-name">{f.name}</span>
            <TileStatus f={f} placed={f.id === here.placed} shelbyHere={view.shop.here} onMake={() => run("home_make", { id: f.id })} />
          </div>
        ))}
        {here.optional && (
          <div className={`tile owned${here.placed === null ? " placed" : ""}`} onClick={() => place(null)} onPointerEnter={() => setHovered(null)}>
            <span className="tile-icon">⬜</span>
            <span className="tile-name">Nothing</span>
            <span className="tile-status">{here.placed === null ? "in use" : "leave it bare"}</span>
          </div>
        )}
      </div>
      <p className="tile-note">{shown ? `${shown.icon} ${shown.note}` : "Left bare, for now."}</p>
      <p className="hint">Furniture uses extra treasures only. Keepsake pieces just need the keepsake found, and it stays on the shelf.</p>
    </>
  );
}

/** Under a tile: in use, a cost and a Make button, Shelby's price, or what's missing. */
function TileStatus({ f, placed, shelbyHere, onMake }: { f: Furniture; placed: boolean; shelbyHere: boolean; onMake: () => void }) {
  if (f.owned) return <span className="tile-status">{placed ? "✓ in use" : "use it"}</span>;
  const how = f.how;
  if (how.kind === "shelby") {
    return (
      <span className="tile-status" title={shelbyHere ? "Shelby is here: trade in the Shelby tab" : "Trade with Shelby when it visits"}>
        Shelby's
        <br />
        {how.common} common{how.rare > 0 && `, ${how.rare} rare`}
      </span>
    );
  }
  if (how.kind === "start") return null;
  const [keepsake] = how.needs;
  if (how.kind === "keepsake" && !keepsake.have) {
    return (
      <span className="tile-status locked" title={`Find the ${keepsake.name.toLowerCase()} first`}>
        needs {keepsake.icon}
      </span>
    );
  }
  const needs = how.kind === "keepsake" ? how.needs.slice(1) : how.needs;
  return (
    <>
      <span className="tile-cost">
        {needs.map((n) => (
          <span key={n.name} className={n.have >= n.need ? "" : "short"} title={n.name}>
            {n.icon}
            {Math.min(n.have, n.need)}/{n.need}
          </span>
        ))}
      </span>
      <button
        disabled={!how.ready}
        onClick={(e) => {
          e.stopPropagation();
          onMake();
        }}
      >
        Make
      </button>
    </>
  );
}

function TripCard({ view, onExplore, onRecall }: { view: View; onExplore: () => void; onRecall: () => void }) {
  const [now, setNow] = useState(() => Date.now() / 1000);
  useEffect(() => {
    const id = setInterval(() => setNow(Date.now() / 1000), 1000);
    return () => clearInterval(id);
  }, []);

  const trip = view.trip;
  const helpers: Kind[] = [...view.pack, ...Array<Kind>(view.sunflower_power).fill("sunflower")];
  const packed = (helpers.length > 0 || view.treats.length > 0) && (
    <span className="meta packed">
      For the next trip:{" "}
      {helpers.map((k, i) => (
        <span key={i} className="chip">
          {seedIcon(view, k)} {BOOSTS[k]}
        </span>
      ))}
      {view.treats.map((r, i) => (
        <span key={`t${i}`} className="chip boost">
          {recipeIcon(view, r)} {TREATS[r]}
        </span>
      ))}
    </span>
  );
  if (!trip) {
    return (
      <section className="trip">
        <div className="trip-text">
          <strong>Mochi is home</strong>
          <span className="meta">Start a focus session and Mochi explores while you work: the longer, the more it finds.</span>
          {packed}
        </div>
        <button className="primary" onClick={onExplore}>
          Explore · {view.explore_minutes} min
        </button>
      </section>
    );
  }
  const total = Math.max(1, trip.ends_at - trip.started_at);
  const left = Math.max(0, Math.round(trip.ends_at - now));
  const clock = `${Math.floor(left / 60)}:${String(left % 60).padStart(2, "0")}`;
  const done = Math.min(1, Math.max(0, 1 - left / total));
  return (
    <section className="trip out">
      <div className="trip-text">
        <strong>Exploring {trip.place}</strong>
        <span className="meta">
          {trip.kind === "focus" ? `Home when your focus session ends (${clock}).` : `Back in ${clock}.`}
          {trip.critter?.companion && (
            <>
              {" "}
              <CritterArt id={trip.critter.id} emoji={trip.critter.icon} size={18} className="inline" /> The{" "}
              {trip.critter.name.toLowerCase()} came along.
            </>
          )}
        </span>
        <span className="trail-bar" aria-hidden>
          <span style={{ width: `${done * 100}%` }} />
          <span className="trail-walker" style={{ left: `${done * 100}%` }}>
            <Icon name="paw" />
          </span>
        </span>
        {packed}
      </div>
      {trip.kind === "explore" && <button onClick={onRecall}>Call home</button>}
    </section>
  );
}

/** Toss a spare treasure in to choose the next trip's place, or for luck. */
function WishingWell({ view, onWish }: { view: View; onWish: (wish: Wish | null) => void }) {
  const spares = view.spare_common + view.spare_rare;
  const total = view.finds.reduce((n, f) => n + f.count, 0);
  const places = view.places.filter((p) => p.unlocked);
  const wished = view.wish;
  const describe = (w: Wish) =>
    w.kind === "luck" ? "luck: rare finds more likely" : `a trip to ${view.places.find((p) => p.key === w.treasure)?.name ?? "somewhere special"}`;
  const [open, setOpen] = useState(false);
  if (wished) {
    return (
      <section className="well wished">
        <span className="well-line">Mochi wished for {describe(wished)}. It comes true on the next trip.</span>
        <button className="small" onClick={() => onWish(null)}>
          Take it back
        </button>
      </section>
    );
  }
  return (
    <section className={open ? "well open" : "well"}>
      <button className="well-toggle" aria-expanded={open} onClick={() => setOpen((o) => !o)}>
        <span className="well-line">
          <strong>Wishing well</strong>
          <span className="meta"> · {spares > 0 ? `${spares} extra treasure${spares === 1 ? "" : "s"} to wish with` : "no extras yet"}</span>
        </span>
        <span className="well-caret">{open ? "▴" : "▾"}</span>
      </button>
      {open && (
        <div className="well-body">
          <span className="meta">Toss in an extra treasure to wish for the next trip. {spareLine(total, spares)}</span>
          <div className="wishes">
            <button disabled={spares === 0} onClick={() => onWish({ kind: "luck" })}>
              Luck
            </button>
            {places.map((p) => (
              <button key={p.key} disabled={spares === 0} onClick={() => onWish({ kind: "place", treasure: p.key })}>
                {placeIcon(view, p)} {capitalize(p.name.replace(/^the /, ""))}
              </button>
            ))}
          </div>
        </div>
      )}
    </section>
  );
}

function Stories({ view, run }: { view: View; run: (cmd: string, args?: Record<string, unknown>) => Promise<void> }) {
  // The story just deleted can be brought back for a few seconds.
  const [undo, setUndo] = useState<number | null>(null);
  // The newest story starts open and the rest folded; these are the ones the
  // user flipped from that.
  const [flipped, setFlipped] = useState<Set<number>>(new Set());
  const flip = (at: number) =>
    setFlipped((f) => {
      const next = new Set(f);
      if (!next.delete(at)) next.add(at);
      return next;
    });
  useEffect(() => {
    if (undo === null) return;
    const id = setTimeout(() => setUndo(null), 6000);
    return () => clearTimeout(id);
  }, [undo]);

  const undoBar = undo !== null && (
    <p className="undo">
      Story deleted. What Mochi found is kept.{" "}
      <button
        onClick={() => {
          setUndo(null);
          run("adventure_undo_delete");
        }}
      >
        Undo
      </button>
    </p>
  );
  if (view.journal.length === 0) {
    return undoBar || <p className="empty">No adventures yet. Send Mochi exploring, or start a focus session.</p>;
  }
  const stamp = (e: Entry) => (
    <span className="meta stamp">
      {storyTime(e.at)} · {e.minutes} min · power {e.power}
    </span>
  );
  const rare = (e: Entry) =>
    (e.rare ?? 0) > 0 && <span className="chip rare">{e.rare === 1 ? "A rare find" : `${e.rare} rare finds`}</span>;
  return (
    <>
    {undoBar}
    <ul className="stories">
      {view.journal.map((e, i) => {
        const day = storyDay(e.at);
        const heading = i === 0 || storyDay(view.journal[i - 1].at) !== day;
        const open = (i === 0) !== flipped.has(e.at);
        const head = heading && <li className="story-day">{day}</li>;
        if (!open) {
          return (
            <Fragment key={e.at}>
              {head}
              <li className="folded">
                <button className="story-toggle" aria-expanded={false} onClick={() => flip(e.at)}>
                  <span className="story-head">
                    {stamp(e)}
                    {rare(e)}
                  </span>
                  <span className="excerpt">{e.story}</span>
                  {e.loot.length > 0 && (
                    <span className="loot-mini" aria-hidden>
                      {e.loot.slice(0, 6).map((l, j) => (
                        <LootIcon key={j} loot={l} view={view} />
                      ))}
                      {e.loot.length > 6 && <span className="more">+{e.loot.length - 6}</span>}
                    </span>
                  )}
                </button>
              </li>
            </Fragment>
          );
        }
        return (
        <Fragment key={e.at}>
        {head}
        <li>
          <div className="story-head">
            <button className="story-toggle stamp-toggle" aria-expanded title="Fold this story" onClick={() => flip(e.at)}>
              {stamp(e)}
            </button>
            <button
              className="delete-story"
              title="Delete this story (what Mochi found is kept)"
              aria-label="Delete this story"
              onClick={() => {
                setUndo(e.at);
                run("adventure_delete_story", { at: e.at });
              }}
            >
              ×
            </button>
            {rare(e)}
          </div>
          <p className="story">{e.story}</p>
          {e.meeting && <MeetingLine view={view} meeting={e.meeting} />}
          {e.traveller && (
            <p className={e.traveller.event === "arrive" ? "unlock traveller-line" : "meeting traveller-line"}>
              <CritterArt id={e.traveller.folk ?? ""} emoji={e.traveller.icon} size={22} className="inline" />{" "}
              {e.traveller.line.startsWith(e.traveller.icon) ? e.traveller.line.slice(e.traveller.icon.length).trimStart() : e.traveller.line}
              {e.traveller.news && <span className="traveller-news">{e.traveller.news}</span>}
            </p>
          )}
          {e.lucky && <p className="unlock">A lucky wish came along.</p>}
          {e.treats?.length > 0 && (
            <div className="loot">
              <span className="meta">Snacks</span>
              {e.treats.map((r, i) => (
                <span key={i} className="chip boost">
                  {recipeIcon(view, r)} {TREATS[r]}
                </span>
              ))}
            </div>
          )}
          {e.unlocks?.map((line) => (
            <p key={line} className="unlock">
              {line}
            </p>
          ))}
          {e.boosts?.length > 0 && (
            <div className="loot">
              <span className="meta">Helped by</span>
              {e.boosts.map((k, i) => (
                <span key={i} className="chip boost">
                  {seedIcon(view, k)} {BOOSTS[k]}
                </span>
              ))}
            </div>
          )}
          {e.loot.length > 0 && (
            <div className="loot">
              {e.loot.map((l, i) => (
                <LootChip key={i} loot={l} view={view} />
              ))}
            </div>
          )}
        </li>
        </Fragment>
        );
      })}
    </ul>
    </>
  );
}

/** Which day heading a story goes under. */
function storyDay(at: number) {
  const d = new Date(at * 1000);
  const start = (x: Date) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const days = Math.round((start(new Date()) - start(d)) / 86_400_000);
  if (days <= 0) return "Today";
  if (days === 1) return "Yesterday";
  if (days < 7) return "This week";
  return "Earlier";
}

/** A story's stamp: the time alone under "Today" and "Yesterday", which already say the day. */
function storyTime(at: number) {
  const day = storyDay(at);
  if (day === "Today" || day === "Yesterday")
    return new Date(at * 1000).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  return formatWhen(at);
}

/** Just the icon of a find, for a folded story's summary. */
function LootIcon({ loot, view }: { loot: Loot; view: View }) {
  if (loot.kind === "berries") return <span>🍓</span>;
  if (loot.kind === "seed") return <span>{view.seeds.find((x) => x.kind === loot.seed)?.icon ?? "🌱"}</span>;
  if (loot.kind === "treasure") return <span>{view.finds.find((f) => f.id === loot.id)?.icon ?? "✦"}</span>;
  const item = view.owned.find((o) => o.id === loot.id);
  return item ? <ItemIcon item={item} size={15} /> : null;
}

function LootChip({ loot, view }: { loot: Loot; view: View }) {
  if (loot.kind === "berries") return <span className="chip">🍓 ×{loot.count}</span>;
  if (loot.kind === "seed") {
    const seed = view.seeds.find((x) => x.kind === loot.seed);
    return <span className={seed?.rare ? "chip seed rare" : "chip seed"}>{seed ? `${seed.icon} ${seed.name} seed` : loot.seed}</span>;
  }
  if (loot.kind === "treasure") {
    const t = view.finds.find((f) => f.id === loot.id);
    return <span className={t?.rare ? "chip rare" : "chip"}>{t ? `${t.icon} ${t.name}` : loot.id}</span>;
  }
  const item = view.owned.find((o) => o.id === loot.id);
  if (!item) return <span className="chip">{loot.id}</span>;
  return (
    <span className="chip gear">
      <ItemIcon item={item} size={16} /> {item.name} {loot.level === 0 ? "(new!)" : `+${loot.level}`}
    </span>
  );
}

function Finds({ view }: { view: View }) {
  const everyday = view.finds.filter((f) => f.when.kind === "always");
  const keepsakes = view.finds.filter((f) => f.when.kind !== "always");
  const common = everyday.filter((f) => !f.rare);
  const commonFound = common.filter((f) => f.count > 0).length;
  const allFound = everyday.filter((f) => f.count > 0).length;
  return (
    <>
      <ul className="goals">
        <li className={view.satchel ? "done" : ""}>
          <span className="find-icon">🎒</span>
          <div className="gear-text">
            <span className="gear-name">Explorer's satchel</span>
            <span className="meta">
              {view.satchel ? "Earned! A charm with +1 find." : `Find all ${common.length} common treasures (${commonFound}/${common.length}).`}
            </span>
          </div>
        </li>
        <li className={view.badge ? "done" : ""}>
          <span className="find-icon">🏅</span>
          <div className="gear-text">
            <span className="gear-name">Explorer's badge</span>
            <span className="meta">
              {view.badge ? "Earned! Mochi wears it everywhere." : `Find every treasure (${allFound}/${everyday.length}).`}
            </span>
          </div>
        </li>
      </ul>

      <h2>Places</h2>
      <p className="hint">Rare treasures and power open new places, for good. Mochi heads there now and then.</p>
      <ul className="goals">
        {view.places.map((p) => {
          return p.unlocked ? (
            <li key={p.key} className="done">
              <span className="find-icon">{placeIcon(view, p)}</span>
              <div className="gear-text">
                <span className="gear-name">{capitalize(p.name)}</span>
                <span className="meta">{p.good_for}</span>
              </div>
            </li>
          ) : (
            <li key={p.key} className="unfound">
              <span className="find-icon">🔒</span>
              <div className="gear-text">
                <span className="gear-name">{p.needs_power ? capitalize(p.name) : "A hidden place"}</span>
                <span className="meta">
                  {p.needs_power
                    ? `Reach power ${p.needs_power} to go there (now ${view.power}). ${p.good_for}`
                    : "Find a rare treasure to open it."}
                </span>
              </div>
            </li>
          );
        })}
      </ul>

      <h2>Treasures</h2>
      <ul className="finds">
      {everyday.map((f) =>
        f.count > 0 ? (
          <li key={f.id} className={f.rare ? "rare" : ""} title={f.rare ? "Rare find" : undefined}>
            <span className="find-icon">{f.icon}</span>
            <span className="find-name">{f.name}</span>
            <span className="meta">×{f.count}</span>
          </li>
        ) : (
          <li key={f.id} className="unfound" title={f.rare ? "A rare find, not found yet" : "Not found yet"}>
            <span className="find-icon">?</span>
            <span className="find-name">{f.rare ? "Something rare" : "Not found yet"}</span>
          </li>
        ),
      )}
      </ul>

      <h2>Keepsakes</h2>
      <p className="hint">
        Each season has a keepsake Mochi can only find then, and on holidays Mochi brings you one. They're just for keeping:
        never spent, and not needed for the badge.
      </p>
      <ul className="finds">
        {keepsakes.map((f) =>
          f.count > 0 ? (
            <li key={f.id} className="keepsake">
              <span className="find-icon">{f.icon}</span>
              <span className="find-name">{f.name}</span>
              <span className="meta">×{f.count}</span>
            </li>
          ) : (
            <li key={f.id} className="unfound" title="Not found yet">
              <span className="find-icon">?</span>
              <span className="find-name">{whenText(f.when)}</span>
            </li>
          ),
        )}
      </ul>
    </>
  );
}

function whenText(when: When) {
  if (when.kind === "season") return `Found in ${when.of}`;
  if (when.kind === "holiday") return `A gift on ${HOLIDAY_NAMES[when.of]}`;
  return "Not found yet";
}

/** Shelby the traveling snail's wares, for extra treasures. */
function ShelbyShop({ view, onBuy }: { view: View; onBuy: (id: string) => void }) {
  const { shop } = view;
  return (
    <>
      <div className="shelby-card">
        <span className="shelby-icon">🐌</span>
        <div>
          <span className="gear-name">Shelby, the traveling snail</span>
          <span className="meta">
            {shop.here
              ? "is visiting the garden today! “Slow and steady, friend. Spare treasures for my wares?”"
              : `is out on the road. Back in about ${shop.back_in} day${shop.back_in === 1 ? "" : "s"}.`}
          </span>
        </div>
      </div>
      <p className="hint">
        Shelby takes extra treasures only: Mochi keeps the first of each kind. Extras now: {view.spare_common} common,{" "}
        {view.spare_rare} rare.
      </p>
      <ul className="gear wares">
        {shop.wares.map((w) => {
          const short = view.spare_common < w.common || view.spare_rare < w.rare;
          const why = !shop.here ? "Shelby isn't here today" : w.gone ?? (short ? "Not enough extra treasures yet" : null);
          return (
            <li key={w.id} className={w.gone ? "unfound" : ""}>
              <span className="emoji-icon" style={{ fontSize: 22 }}>
                {w.icon}
              </span>
              <div className="gear-text">
                <span className="gear-name">{w.name}</span>
                <span className="ingredients">
                  <span className={view.spare_common >= w.common ? "chip" : "chip short"}>
                    {w.common} common
                  </span>
                  {w.rare > 0 && <span className={view.spare_rare >= w.rare ? "chip rare" : "chip short"}>{w.rare} rare</span>}
                </span>
                <span className="meta">{w.gone ?? w.note}</span>
              </div>
              <button disabled={why !== null} title={why ?? `Trade for the ${w.name.toLowerCase()}`} onClick={() => onBuy(w.id)}>
                Trade
              </button>
            </li>
          );
        })}
      </ul>
      <p className="hint">Shelby comes by every few days and stays the whole day. Seeds restock every visit.</p>
    </>
  );
}

/** What happened with a critter on a trip. */
function MeetingLine({ view, meeting }: { view: View; meeting: Meeting }) {
  const c = view.critters.find((c) => c.id === meeting.id);
  if (!c) return null;
  const name = c.name.toLowerCase();
  const text = meeting.companion
    ? `Mochi's friend the ${name} came along for the walk.`
    : meeting.befriended
      ? `A new friend: the ${name}!`
      : `A ${name} peeked out, but stayed shy.`;
  return (
    <p className={meeting.befriended ? "unlock" : "meeting"}>
      <CritterArt id={c.id} emoji={c.icon} size={22} className="inline" /> {text}
    </p>
  );
}

/** The friends album: who Mochi has met, and clues for the rest. */
function Friends({ view, onGive }: { view: View; onGive: (id: string) => void }) {
  return (
    <>
      <Road view={view} onGive={onGive} />
      <h2>Critter friends</h2>
      <p className="hint">
        A critter lives in each place. Bring along what it likes (gear, a snack, a garden helper) and it becomes a friend for
        good, helping a little on every trip after, and now and then it visits the garden with a little gift. A shy one leaves a
        hint.
      </p>
      <ul className="goals friends">
        {view.critters.map((c) =>
          c.friend ? (
            <li key={c.id} className="done">
              <CritterArt id={c.id} emoji={c.icon} size={46} className="album" />
              <div className="gear-text">
                <span className="gear-name">
                  {c.name}
                  {c.visiting && <span className="tag visiting">in the garden today</span>}
                </span>
                <span className="meta">
                  Lives in {c.place}. {c.bonus_text}
                </span>
              </div>
            </li>
          ) : c.seen ? (
            <li key={c.id} className="seen">
              <CritterArt id={c.id} emoji={c.icon} size={46} className="album shy" />
              <div className="gear-text">
                <span className="gear-name">{c.name} (shy)</span>
                <span className="meta">
                  In {c.place}. {c.hint}
                </span>
              </div>
            </li>
          ) : (
            <li key={c.id} className="unfound">
              <span className="find-icon">?</span>
              <div className="gear-text">
                <span className="gear-name">Not met yet</span>
                <span className="meta">{c.place_known ? `Someone lives in ${c.place}.` : "Someone lives in a hidden place."}</span>
              </div>
            </li>
          ),
        )}
      </ul>
    </>
  );
}

/** Travellers Mochi knows from the road, what they're up to and what they asked for. */
export function Road({ view, onGive }: { view: View; onGive: (id: string) => void }) {
  const { roster, farewells } = view.travellers;
  return (
    <section className="road">
      <h2>On the road</h2>
      {roster.length === 0 ? (
        <p className="hint">No travellers yet. Mochi meets them now and then on its trips: wanderers with lives of their own.</p>
      ) : (
        <p className="hint">Wanderers Mochi meets on its trips. They help out, sometimes ask for a spare treasure, and one day move on.</p>
      )}
      <ul className="travellers">
        {roster.map((t) => (
          <li key={t.id}>
            <CritterArt id={t.folk} emoji={t.icon} size={44} className="album traveller-art" />
            <div className="gear-text">
              <span className="gear-name">
                {t.name} <span className="meta">the {t.noun}</span>
              </span>
              <span className="meta">{capitalize(t.personality)} · met {t.met === 1 ? "once" : `${t.met} times`}</span>
              <span className="traveller-life">{t.life}</span>
              {t.news && t.news !== t.life && <span className="traveller-news">{t.news}</span>}
              {t.ask && (
                <span className="traveller-ask">
                  <span>
                    Asked for {t.ask.icon} {t.ask.words}
                    <span className="meta"> · {t.ask.spare} spare</span>
                  </span>
                  <button
                    className="small"
                    disabled={t.ask.spare < t.ask.count}
                    title={t.ask.spare < t.ask.count ? "Only extras can be given: Mochi keeps the first of each treasure" : `Give ${t.name} ${t.ask.words}`}
                    onClick={() => onGive(t.id)}
                  >
                    Give
                  </button>
                </span>
              )}
              {t.thanking && <span className="tag thanking">Will come back to say thank you</span>}
            </div>
          </li>
        ))}
      </ul>
      {farewells.length > 0 && (
        <details className="farewells">
          <summary>Moved on ({farewells.length})</summary>
          <ul>
            {farewells.map((f) => (
              <li key={`${f.at}-${f.name}`}>
                <CritterArt id={f.folk} emoji={f.icon} size={22} className="inline" />
                <span>
                  <b>{f.name}</b> <span className="meta">{f.line}</span>
                </span>
              </li>
            ))}
          </ul>
        </details>
      )}
    </section>
  );
}

/** "2 treasures, but no extras yet: Mochi keeps the first of each kind." */
function spareLine(total: number, spares: number) {
  if (spares > 0) return `Extras to spend: ${spares}.`;
  if (total === 0) return "No treasures yet.";
  return `You have ${total} treasure${total === 1 ? "" : "s"}, but no extras yet: Mochi keeps the first of each kind, and copies after that can be spent.`;
}

function capitalize(text: string) {
  return text.charAt(0).toUpperCase() + text.slice(1);
}

function Gear({
  view,
  onEquip,
  onPolish,
}: {
  view: View;
  onEquip: (slot: Slot, id: string | null) => void;
  onPolish: (id: string) => void;
}) {
  const slots: { slot: Slot; title: string; equipped: string | null; hint: string }[] = [
    { slot: "weapon", title: "Weapon", equipped: view.weapon, hint: "Mochi shows it off when it sets out and comes home." },
    { slot: "charm", title: "Charm", equipped: view.charm, hint: "Tucked away for luck." },
    {
      slot: "hat",
      title: "Hat",
      equipped: view.hat,
      hint: "Lighter than other gear (power 1 to 3). Mochi wears it setting out, coming home, and on the trail in adventure mode.",
    },
  ];
  return (
    <>
      {slots.map(({ slot, title, equipped, hint }) => {
        const items = view.owned.filter((o) => o.slot === slot);
        return (
          <section key={slot}>
            <h2>{title}</h2>
            <p className="hint">{hint}</p>
            <ul className="gear">
              {items.map((item) => {
                const on = equipped === item.id;
                return (
                  <li key={item.id} className={on ? "on" : ""}>
                    <ItemIcon item={item} size={28} />
                    <div className="gear-text">
                      <span className="gear-name">
                        {item.name}
                        {item.level > 0 && <span className="level"> +{item.level}</span>}
                        <span className="meta"> · power {item.power + item.level}</span>
                      </span>
                      <span className="meta">{[PERKS[item.perk], item.note].filter(Boolean).join(" · ")}</span>
                    </div>
                    {item.level < view.max_level && (
                      <button
                        className="polish"
                        disabled={view.spare_common < view.polish_cost[item.level]}
                        title={`Polish to +${item.level + 1} with ${view.polish_cost[item.level]} extra common treasures (you have ${view.spare_common})`}
                        onClick={() => onPolish(item.id)}
                      >
                        Polish · {view.polish_cost[item.level]}
                      </button>
                    )}
                    <button onClick={() => onEquip(slot, on ? null : item.id)}>{on ? "Unequip" : "Equip"}</button>
                  </li>
                );
              })}
              {items.length === 0 && <p className="empty">None yet. Mochi might find one out there.</p>}
            </ul>
          </section>
        );
      })}
      <p className="hint">
        Finding something again makes it stronger, up to +{view.max_level}. So does polishing it with extra common treasures:
        Mochi keeps the first of each kind for its collection, and only copies after that can be spent. Extra common treasures
        now: {view.spare_common}.
      </p>
      <p className="hint">
        Mochi finds gear up to power {view.odds.gear_cap} now.
        {view.odds.next_gear &&
          ` Reach power ${view.odds.next_gear[0]} to find power ${view.odds.next_gear[1]} gear too.`}
      </p>
    </>
  );
}

function Garden({
  view,
  onPullUp,
  onPlantNext,
}: {
  view: View;
  onPullUp: (id: number) => void;
  onPlantNext: (kind: Kind) => void;
}) {
  const name = (k: Kind) => view.seeds.find((x) => x.kind === k)?.name ?? k;
  const pouch = new Map<Kind, number>();
  view.pouch.forEach((k) => pouch.set(k, (pouch.get(k) ?? 0) + 1));
  const next = view.pouch[0];
  // Pulling up asks once more, on the same button.
  const [asking, setAsking] = useState<number | null>(null);
  useEffect(() => {
    if (asking === null) return;
    const id = setTimeout(() => setAsking(null), 4000);
    return () => clearTimeout(id);
  }, [asking]);
  return (
    <>
      <h2>Growing</h2>
      {view.garden.length === 0 ? (
        <p className="empty">Nothing planted yet. Give Mochi a strawberry, or bring seeds home from an adventure.</p>
      ) : (
        <ul className="growing">
          {view.garden.map((p) => (
            <li key={p.id} className={p.dormant ? "dormant" : ""}>
              <button
                className={asking === p.id ? "pull-up asking" : "pull-up"}
                title={asking === p.id ? "Click again to pull it up" : `Pull up this ${name(p.kind).toLowerCase()}`}
                aria-label={`Pull up this ${name(p.kind).toLowerCase()}`}
                onClick={() => {
                  if (asking === p.id) {
                    setAsking(null);
                    onPullUp(p.id);
                  } else {
                    setAsking(p.id);
                  }
                }}
              >
                {asking === p.id ? "Pull up?" : "×"}
              </button>
              <span className="find-icon">{seedIcon(view, p.kind)}</span>
              <span className="find-name">{name(p.kind)}</span>
              <span className="meta">{growth(p)}</span>
            </li>
          ))}
        </ul>
      )}

      <h2>Seed pouch</h2>
      {pouch.size === 0 ? (
        <p className="empty">Empty. Mochi plants seeds from adventures as soon as there's room.</p>
      ) : (
        <div className="loot pouch">
          {[...pouch].map(([k, n]) => (
            <button
              key={k}
              className={k === next ? "chip seed next" : "chip seed"}
              title={k === next ? "Mochi plants this one next" : "Plant this one next"}
              onClick={() => k !== next && onPlantNext(k)}
            >
              {seedIcon(view, k)} {name(k)} ×{n}
              {k === next && <span className="next-tag">next</span>}
            </button>
          ))}
        </div>
      )}
      <p className="hint">
        Tap a seed to have Mochi plant it next. When the garden is full, Mochi makes room by pulling up a season-only plant
        resting out of its season, then its oldest strawberry plant, then the oldest of whatever it grows most. Press × on a
        plant to pull it up yourself.
      </p>

      <h2>Seeds</h2>
      <ul className="gear">
        {view.seeds.map((seed) => (
          <li key={seed.kind}>
            <span className="emoji-icon" style={{ fontSize: 22 }}>
              {seed.icon}
            </span>
            <div className="gear-text">
              <span className="gear-name">
                {seed.name}
                <span className="meta">
                  {" · "}
                  {seed.season
                    ? `${seed.season} only`
                    : seed.found
                      ? seed.rare
                        ? "rare find"
                        : "found on adventures"
                      : "spreads on its own"}
                </span>
              </span>
              <span className="meta">{seed.benefit}</span>
            </div>
          </li>
        ))}
      </ul>
      <p className="hint">
        Mochi packs up to {view.pack_limit} things for the next trip. They're used up only by a trip long enough to find something.
      </p>
    </>
  );
}

function growth(p: GrowingPlant) {
  if (p.dormant && p.stage !== "seed" && p.stage !== "sprout") return "resting until its season";
  switch (p.stage) {
    case "seed":
      return "just planted";
    case "sprout":
      return "sprouting";
    case "bush":
      return "growing";
    case "flower":
      return "flowering";
  }
  if (p.kind === "sunflower") return "in bloom: +1 power next trip";
  if (p.kind === "moonflower" && !p.open) return "opens after dark";
  if (p.kind === "pumpkin" || p.kind === "watermelon") return "ripe!";
  if (p.kind === "fir") return p.fruits > 0 ? "something under it!" : "waiting";
  return p.fruits > 0 ? `${p.fruits} ready` : "regrowing";
}

function Kitchen({ view, onCook }: { view: View; onCook: (recipe: Recipe) => void }) {
  const treasure = (id: string) => view.finds.find((f) => f.id === id);
  const extra = (id: string) => Math.max(0, (treasure(id)?.count ?? 0) - 1);
  const stocked = (k: Kind) => view.pantry.find(([kind]) => kind === k)?.[1] ?? 0;
  return (
    <>
      <h2>Pantry</h2>
      <div className="loot">
        {view.pantry.map(([k, have, cap]) => (
          <span key={k} className="chip seed">
            {seedIcon(view, k)} {have}/{cap}
          </span>
        ))}
        <span className="chip boost">
          Treats {view.treats.length}/{view.treat_limit}
        </span>
      </div>
      <p className="hint">
        When Mochi harvests, it keeps some fruit here for cooking: strawberries unless it's tired, blueberries unless it's
        feeling low, and a pumpkin if there's room.
      </p>

      <h2>Recipes</h2>
      <ul className="gear recipes">
        {view.recipes.map((r) =>
          r.known ? (
            <li key={r.recipe}>
              <span className="emoji-icon" style={{ fontSize: 22 }}>
                {r.icon}
              </span>
              <div className="gear-text">
                <span className="gear-name">{r.name}</span>
                <span className="ingredients">
                  {r.treasures.map(([id, n]) => (
                    <span key={id} className={extra(id) >= n ? "chip" : "chip short"}>
                      {treasure(id)?.icon} {extra(id)}/{n}
                    </span>
                  ))}
                  {r.produce.map(([k, n]) => (
                    <span key={k} className={stocked(k) >= n ? "chip seed" : "chip short"}>
                      {seedIcon(view, k)} {stocked(k)}/{n}
                    </span>
                  ))}
                </span>
                <span className="meta">{r.effect}</span>
              </div>
              <button disabled={r.blocked !== null} title={r.blocked ?? `Cook ${r.name.toLowerCase()}`} onClick={() => onCook(r.recipe)}>
                Cook
              </button>
            </li>
          ) : (
            <li key={r.recipe} className="unfound">
              <span className="find-icon">🔒</span>
              <div className="gear-text">
                <span className="gear-name">A recipe Mochi hasn't thought of yet</span>
                <span className="meta">Find more kinds of treasure to discover it.</span>
              </div>
            </li>
          ),
        )}
      </ul>
      <p className="hint">Recipes use extra treasures only: the first of each kind stays in the collection.</p>
    </>
  );
}

function recipeIcon(view: View, recipe: Recipe) {
  return view.recipes.find((r) => r.recipe === recipe)?.icon ?? "🍽";
}

function seedIcon(view: View, kind: Kind) {
  return view.seeds.find((x) => x.kind === kind)?.icon ?? "🌱";
}

function ItemIcon({ item, size }: { item: Item; size: number }) {
  if (item.slot === "weapon") return <WeaponIcon id={item.id} size={size} />;
  if (item.slot === "hat") return <HatIcon id={item.id} size={size * 0.75} />;
  if (item.slot === "charm") return <CharmIcon id={item.id} size={size} />;
  return (
    <span className="emoji-icon" style={{ fontSize: size * 0.8 }}>
      {item.icon}
    </span>
  );
}

function formatWhen(at: number) {
  const d = new Date(at * 1000);
  const today = new Date();
  const time = d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  if (d.toDateString() === today.toDateString()) return `Today ${time}`;
  return `${d.toLocaleDateString([], { month: "short", day: "numeric" })} ${time}`;
}
