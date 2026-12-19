import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useZoomedPage } from "./petSize";
import Strawberry from "./Strawberry";
import "./Toy.css";

type Kind = "ball" | "strawberry";

/** The toy's own little window: Rust moves it; this just draws it spinning. */
export default function ToyView() {
  const [kind, setKind] = useState<Kind>("ball");
  const [angle, setAngle] = useState(0);
  useZoomedPage();

  useEffect(() => {
    const off = listen<[Kind, number]>("toy-state", (e) => {
      setKind(e.payload[0]);
      setAngle(e.payload[1]);
    });
    return () => {
      off.then((f) => f());
    };
  }, []);

  return (
    <div
      className="toy"
      title="Drag to throw · double-click to put away"
      onPointerDown={(e) => e.button === 0 && invoke("toy_pointer_down")}
      onDoubleClick={() => invoke("toy_away")}
      onContextMenu={(e) => e.preventDefault()}
    >
      {/* A fixed 40 px drawing in the middle: Windows may make the window wider than asked. */}
      <svg viewBox="-20 -20 40 40" style={{ transform: `rotate(${angle}deg)` }} aria-hidden>
        {kind === "ball" ? <Ball /> : <Strawberry y={-1} scale={1.25} />}
      </svg>
    </div>
  );
}

function Ball() {
  return (
    <g>
      <circle r="13" fill="#fff" />
      <path d="M0 0 L 0 -13 A 13 13 0 0 1 11.26 6.5 Z" fill="#ff7a7a" />
      <path d="M0 0 L 11.26 6.5 A 13 13 0 0 1 -11.26 6.5 Z" fill="#6fb3ff" />
      <circle r="3" fill="#ffd35c" />
      <circle r="13" className="outline" />
      <path d="M-7 -8 A 9 9 0 0 1 -2 -10" className="shine" />
    </g>
  );
}
