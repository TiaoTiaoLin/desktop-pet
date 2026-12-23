import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useZoomedPage } from "./petSize";
import { usePlatform, useReportPointer } from "./platform";
import Strawberry from "./Strawberry";
import { Shade } from "./Shading";
import "./Toy.css";

type Kind = "ball" | "strawberry";

/** The toy's own little window: Rust moves it; this just draws it spinning. */
export default function ToyView() {
  const [kind, setKind] = useState<Kind>("ball");
  const [angle, setAngle] = useState(0);
  useZoomedPage();
  useReportPointer(usePlatform().pointer);

  useEffect(() => {
    const off = listen<[Kind, number]>("toy-state", (e) => {
      setKind(e.payload[0]);
      setAngle(e.payload[1]);
    });
    off.then(() => invoke("pet_ready"));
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
      <Shade d="M12.600 -3.300 A 13 13 0 0 1 -10.500 7.700 C -1 10.500, 9.500 6.500, 12.600 -3.300 Z" />
      <path d="M0 0 L 0 -13 M 0 0 L 11.260 6.500 M 0 0 L -11.260 6.500" stroke="#3b2f4a" strokeWidth="1.300" />
      <circle r="3.200" fill="#ffd35c" stroke="#3b2f4a" strokeWidth="1.400" />
      <circle cx="-0.900" cy="-0.900" r="0.900" fill="#fff" />
      <circle r="13" className="outline" />
      <path d="M-7 -8 A 9 9 0 0 1 -2 -10" className="shine" />
    </g>
  );
}
