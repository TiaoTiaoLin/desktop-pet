import { useCallback, useEffect, useRef, useState, type CSSProperties } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { usePetSize } from "./petSize";
import Pet, { type Anim, type Feel, type Gaze, type Outfit, type PlayWall, type WordCard } from "./Pet";
import type { Kind } from "./HeldItem";
import ChatPanel from "./ChatPanel";
import NoticeCard, { type Notice } from "./NoticeCard";
import FocusTimer, { type FocusSession } from "./FocusTimer";
import MenuCard from "./MenuCard";
import { usePlatform, useReportPointer } from "./platform";
import HoverBar, { type BarAction, type NowPlaying } from "./HoverBar";
import type { VoiceStatus } from "./voice";
import type { Settings, WakeState } from "./SettingsView";
import { lowFpsAnimations } from "./lowFps";
import "./App.css";

/** `item`: the weapon, charm or hat in a gear moment (usually what's equipped). */
type PetState = {
  anim: Anim;
  facing: number;
  feel: Feel;
  tired: boolean;
  held: Kind | null;
  item?: string | null;
  /** Being dragged past this outer screen edge (-1 left, 1 right): let go to tuck in. */
  edge?: number;
  /** Near the top of the screen: the tray and bubbles open under its feet. */
  below?: boolean;
  /** Gummy squish compression (0..=100) while held in Catch me!. */
  squish?: number;
  /** Which screen boundary Mochi's feet are planted on during wall/ceiling runs. */
  wall?: PlayWall;
};

/** Notices that show even while Mochi is tucked into an edge: reminders, the
 * focus timer, and help you asked for. The rest wait until it's back out. */
const showsWhileTucked = (id: string) => id.startsWith("reminder-") || ["focus", "check", "word-pick"].includes(id);

/** Rest the cursor this long on Mochi to show the bar; it hides this long after you leave. */
const BAR_SHOW_MS = 400;
const BAR_HIDE_MS = 600;
/** How long a notice or the chat gets smooth frames as it appears. */
const POP_MS = 800;
/** Quick moments that need more frames than Mochi's usual sleepy pace. */
const LIVELY = new Set<Anim>(["drag", "fall", "jump", "loved", "dizzy", "chase", "kick", "zoomies", "spin", "roll", "sneeze", "stretch", "hide", "peekaboo", "cake", "bubblegum", "juggle", "hula", "tea", "plane", "headstand", "float", "play_bounce", "play_launch", "play_charge", "play_wall_land", "play_wall_run", "play_squish"]);

/** Pop-up feedback emitted by Rust each time Mochi is caught in Catch me!. */
type CatchPop = { seq: number; score: number; combo: number; mid_air: boolean; wall: PlayWall };

export default function App() {
  const [state, setState] = useState<PetState>({ anim: "fall", facing: -1, feel: "content", tired: false, held: null });
  // The word card Mochi picked off the screen, while it's in its paws.
  const [word, setWord] = useState<WordCard | null>(null);
  const [gaze, setGaze] = useState<Gaze>([0, 0]);
  const [outfit, setOutfit] = useState<Outfit | null>(null);
  const [nowPlaying, setNowPlaying] = useState<NowPlaying | null>(null);
  const [weapon, setWeapon] = useState<string | null>(null);
  const [hat, setHat] = useState<string | null>(null);
  const [badge, setBadge] = useState(false);
  const [chatOpen, setChatOpen] = useState(false);
  const [notices, setNotices] = useState<Notice[]>([]);
  const [focus, setFocus] = useState<FocusSession | null>(null);
  const [chatStart, setChatStart] = useState<"look" | "listen" | null>(null);
  const [canTalk, setCanTalk] = useState(false);
  const [wake, setWake] = useState<WakeState | null>(null);
  /** Counts "Hi Mochi"s, so an open chat starts listening on each. */
  const [wakes, setWakes] = useState(0);
  /** Just heard "Hi Mochi": the ears flick for a moment. */
  const [heard, setHeard] = useState(false);
  const size = usePetSize();
  const chatOpenRef = useRef(false);
  chatOpenRef.current = chatOpen;
  /** Notices that arrived while Mochi was tucked away; they show once it's out. */
  const [later, setLater] = useState<Notice[]>([]);
  const tucked = state.anim === "tucked" || state.anim === "tuck_peek";
  const tuckedRef = useRef(false);
  tuckedRef.current = tucked;
  const [hover, setHover] = useState(false);
  const [barOpen, setBarOpen] = useState(false);
  const [menuOpen, setMenuOpen] = useState(false);
  const [focusMinutes, setFocusMinutes] = useState(25);
  const [catchPop, setCatchPop] = useState<CatchPop | null>(null);
  const catchTimer = useRef<number | undefined>(undefined);
  const playing = state.anim === "play_bounce" || state.anim === "play_launch" || state.anim === "play_charge" || state.anim === "play_wall_land" || state.anim === "play_wall_run" || state.anim === "play_squish";
  const platform = usePlatform();
  useReportPointer(platform.pointer);
  const hitRef = useRef<HTMLDivElement>(null);
  const panelRef = useRef<HTMLDivElement>(null);
  const barRef = useRef<HTMLDivElement>(null);

  const openChat = useCallback((start: "look" | "listen" | null = null) => {
    setChatStart(start);
    setChatOpen(true);
    invoke("warm_up");
  }, []);


  // Events from Rust: animation state, tray "Talk", notices, focus timer.
  useEffect(() => {
    const offs = [
      listen<PetState>("pet-state", (e) => setState(e.payload)),
      listen<WordCard | null>("pet-word", (e) => setWord(e.payload)),
      listen("open-chat", () => openChat()),
      listen<boolean>("pet-hover", (e) => setHover(e.payload)),
      listen<Gaze>("pet-gaze", (e) => setGaze(e.payload)),
      listen<Outfit | null>("outfit", (e) => setOutfit(e.payload)),
      listen<NowPlaying | null>("now-playing", (e) => setNowPlaying(e.payload)),
      // A newer notice with the same id (e.g. the focus timer) replaces the old one.
      listen<Notice>("notice", (e) => {
        const add = (n: Notice[]) => [...n.filter((x) => x.id !== e.payload.id), e.payload];
        if (tuckedRef.current && !showsWhileTucked(e.payload.id)) setLater(add);
        else setNotices(add);
      }),
      listen<FocusSession | null>("focus-state", (e) => setFocus(e.payload)),
      listen<Settings>("settings-changed", (e) => setFocusMinutes(e.payload.focus_minutes)),
      listen<WakeState>("wake-state", (e) => setWake(e.payload)),
      // "Hi Mochi": open the chat listening, or listen in the open one.
      listen("wake-word", () => {
        setHeard(true);
        setTimeout(() => setHeard(false), 700);
        if (chatOpenRef.current) setWakes((n) => n + 1);
        else openChat("listen");
      }),
      listen<{ weapon: string | null; hat: string | null; badge: boolean }>("adventure-changed", (e) => {
        setWeapon(e.payload.weapon);
        setHat(e.payload.hat);
        setBadge(e.payload.badge);
      }),
      listen<CatchPop>("play-catch", (e) => {
        setCatchPop(e.payload);
        clearTimeout(catchTimer.current);
        catchTimer.current = window.setTimeout(() => setCatchPop(null), 700);
      }),
    ];
    offs[0].then(() => invoke("pet_ready"));
    invoke<Settings>("settings_get").then((s) => setFocusMinutes(s.focus_minutes));
    invoke<FocusSession | null>("focus_state").then(setFocus);
    invoke<Outfit | null>("weather_outfit").then(setOutfit);
    invoke<NowPlaying | null>("media_now").then(setNowPlaying);
    invoke<{ weapon: string | null; hat: string | null; badge: boolean }>("adventure_view").then((v) => {
      setWeapon(v.weapon);
      setHat(v.hat);
      setBadge(v.badge);
    });
    invoke<VoiceStatus>("voice_status").then((v) => setCanTalk(v.listen));
    invoke<WakeState>("wake_state").then(setWake);
    return () => {
      clearTimeout(catchTimer.current);
      offs.forEach((off) => off.then((f) => f()));
    };
  }, [openChat]);

  // Clear menus/old play results while bouncing, and let Esc stop the round.
  useEffect(() => {
    if (!playing) return;
    setMenuOpen(false);
    setChatOpen(false);
    setBarOpen(false);
    setNotices((n) => n.filter((x) => x.id !== "play-result"));
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") invoke("play_stop");
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [playing]);

  // Keep the newest notice in view when they don't all fit.
  useEffect(() => {
    const panel = panelRef.current;
    if (panel) panel.scrollTop = panel.scrollHeight;
  }, [notices]);

  // Grow the window while the menu, the chat or a notice is showing. Only the
  // ones you opened take keyboard focus, so a reminder never interrupts your typing.
  const expanded = !playing && (menuOpen || chatOpen || notices.length > 0);
  const typing = !playing && (chatOpen || menuOpen);
  useEffect(() => {
    invoke("set_panel", { open: expanded, focus: typing });
  }, [expanded, typing]);

  // The menu closes when you click elsewhere, or, if it never had the
  // keyboard, a little after the cursor leaves it.
  useEffect(() => {
    if (!menuOpen) return;
    const close = () => setMenuOpen(false);
    window.addEventListener("blur", close);
    const t = hover || document.hasFocus() ? undefined : setTimeout(close, 2500);
    return () => {
      window.removeEventListener("blur", close);
      clearTimeout(t);
    };
  }, [menuOpen, hover]);

  // The hover bar: show it once the cursor has rested on Mochi for a moment,
  // hide it a little after the cursor leaves.
  useEffect(() => {
    const t = setTimeout(() => setBarOpen(hover), hover ? BAR_SHOW_MS : BAR_HIDE_MS);
    return () => clearTimeout(t);
  }, [hover]);
  const barWanted = barOpen && !expanded;
  useEffect(() => {
    invoke("set_bar", { show: barWanted });
  }, [barWanted]);
  // Out of the way while Mochi is being dragged, flying, jumping or petted.
  useEffect(() => {
    if (tucked || later.length === 0) return;
    setNotices((n) => [...n.filter((x) => !later.some((l) => l.id === x.id)), ...later]);
    setLater([]);
  }, [tucked, later]);

  const barShown =
    barWanted && !["drag", "fall", "jump", "loved", "peek", "hold_word", "tuck_word", "tucked", "tuck_peek", "play_bounce", "play_launch", "play_charge", "play_wall_land", "play_wall_run", "play_squish"].includes(state.anim);

  // A notice or the chat pops in smoothly, then Mochi goes back to its usual
  // pace: a notice may wait for hours, and a chat may be left open.
  const [popping, setPopping] = useState(false);
  useEffect(() => {
    if (!chatOpen && notices.length === 0) return;
    setPopping(true);
    const t = setTimeout(() => setPopping(false), POP_MS);
    return () => {
      clearTimeout(t);
      setPopping(false);
    };
  }, [chatOpen, notices]);

  // Mochi moves slowly, so a few frames a second is plenty and far cheaper:
  // fewer still while it naps or sits about. Whatever you set off yourself (a
  // drag, a throw, petting, the menu) runs smoothly.
  const lively = LIVELY.has(state.anim) || hover || menuOpen || barOpen || popping;
  const calm = ["sleep", "away", "tucked"].includes(state.anim) ? 6 : ["idle", "sit"].includes(state.anim) ? 10 : 15;
  // The chat has little animations of its own, such as while Mochi thinks.
  const fps = lively ? 30 : chatOpen ? 15 : calm;
  // Let Catch me! animations (gummy squish & elastic rebound) run at native refresh rate.
  useEffect(() => (playing ? undefined : lowFpsAnimations(fps)), [fps, playing]);

  function openMenu() {
    if (tucked) return;
    setBarOpen(false);
    setChatOpen(false);
    setMenuOpen(true);
    invoke("tip_used", { key: "pin" });
  }

  /** Remembers how long you like to focus, for next time. */
  async function pickMinutes(minutes: number) {
    setFocusMinutes(minutes);
    const settings = await invoke<Settings>("settings_get");
    invoke("settings_set", { settings: { ...settings, focus_minutes: minutes } });
  }

  function barAction(action: BarAction) {
    setBarOpen(false);
    setMenuOpen(false);
    switch (action) {
      case "chat":
        return openChat();
      case "voice":
        return openChat("listen");
      case "look":
        return openChat("look");
      case "focus":
        return invoke("focus_start", { minutes: focusMinutes });
      case "focus-stop":
        return invoke("focus_stop");
      case "todo":
        return invoke("open_todo");
      case "memories":
        return invoke("open_memories");
      case "learn":
        return invoke("open_learn", { word: null });
      case "journal":
        return invoke("open_journal");
      case "settings":
        return invoke("open_settings");
      case "wake-pause":
        return invoke("wake_pause", { paused: true });
      case "wake-resume":
        return invoke("wake_pause", { paused: false });
      case "check":
        return invoke("check_copied");
      case "menu":
        return openMenu();
      case "slice":
        return invoke("eat_slice");
      case "catch":
        return invoke("play_start");
      case "ball":
      case "strawberry":
        return invoke("toy_toggle", { kind: action });
    }
  }

  // Tell Rust where the pet, bar and panel are, so clicks anywhere else pass through.
  useEffect(() => {
    const elements = [hitRef.current, barRef.current, panelRef.current].filter(
      (el): el is HTMLDivElement => !!el,
    );
    const report = () => {
      const regions = elements.map((el) => {
        const r = el.getBoundingClientRect();
        return { x: r.x, y: r.y, w: r.width, h: r.height };
      });
      invoke("set_hit_regions", { regions });
    };
    report();
    const observer = new ResizeObserver(report);
    elements.forEach((el) => observer.observe(el));
    window.addEventListener("resize", report);
    return () => {
      observer.disconnect();
      window.removeEventListener("resize", report);
    };
  }, [expanded, barShown, size, state.below]);

  function answerNotice(notice: Notice, action: string) {
    setNotices((n) => n.filter((x) => x.id !== notice.id));
    if (action === "reply") openChat();
    else if (action !== "dismiss") invoke("notice_action", { action });
  }

  return (
    <div
      className={`stage${tucked ? ` tuck-${state.facing < 0 ? "right" : "left"}` : ""}${state.below ? " below" : ""}`}
      style={{ "--size": size } as CSSProperties}
      onContextMenu={(e) => {
        e.preventDefault();
        if (playing) invoke("play_stop");
      }}
    >
      {expanded && (
        <div className="panel" ref={panelRef}>
          {notices.map((n) => (
            <NoticeCard key={n.id} notice={n} onAction={(a) => answerNotice(n, a)} />
          ))}
          {menuOpen && (
            <MenuCard
              canTalk={canTalk}
              canLook={platform.look}
              focus={focus}
              focusMinutes={focusMinutes}
              onFocusMinutes={pickMinutes}
              wakePaused={wake?.on ? wake.paused : null}
              onAction={barAction}
              onClose={() => setMenuOpen(false)}
            />
          )}
          {chatOpen && <ChatPanel lookFirst={chatStart === "look"} listenFirst={chatStart === "listen"} wakes={wakes} onClose={() => setChatOpen(false)} />}
        </div>
      )}
      {barShown && (
        <HoverBar
          ref={barRef}
          focusing={focus !== null}
          exploring={focus !== null || ["away", "depart", "trek"].includes(state.anim)}
          focusMinutes={focusMinutes}
          nowPlaying={nowPlaying}
          onAction={barAction}
        />
      )}
      <div
        ref={hitRef}
        className={`hitbox${playing ? " playing" : ""}`}
        onPointerDown={(e) => e.button === 0 && invoke("pointer_down")}
        onPointerUp={(e) => e.button === 0 && invoke("pointer_up")}
        onDoubleClick={() => !playing && openChat()}
        onContextMenu={(e) => {
          if (playing) return;
          e.stopPropagation();
          if (menuOpen) setMenuOpen(false);
          else openMenu();
        }}
      >
        <Pet anim={state.anim} facing={state.facing} feel={state.feel} tired={state.tired} gaze={gaze} outfit={outfit} weapon={weapon} hat={hat} item={state.item ?? null} held={state.held} word={word} badge={badge} listening={!!wake?.on && !wake.paused && wake.listening} heard={heard} squish={state.squish ?? 0} wall={state.wall ?? "floor"} />
        {focus && <FocusTimer session={focus} />}
        {catchPop && (
          <div key={catchPop.seq} className={`catch-pop wall-${catchPop.wall}${catchPop.combo >= 3 ? " hot" : ""}`}>
            <strong>+1{catchPop.mid_air ? " ✦" : ""}</strong>
            {catchPop.combo >= 2 && <span>×{catchPop.combo}</span>}
          </div>
        )}
      </div>
      {!!state.edge && <div className={`tuck-hint ${state.edge < 0 ? "left" : "right"}`}>Let go to tuck in</div>}
    </div>
  );
}
