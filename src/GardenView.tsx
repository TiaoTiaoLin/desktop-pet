import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import Strawberry from "./Strawberry";
import type { Kind } from "./HeldItem";
import { lowFpsAnimations } from "./lowFps";
import "./Garden.css";

type Stage = "seed" | "sprout" | "bush" | "flower" | "fruit";
type Plant = { id: number; x: number; kind: Kind; stage: Stage; fruits: number; open: boolean };

/** Where fruit hangs on a bush. */
const FRUIT_SPOTS = [
  [-10, -14],
  [10, -17],
  [0, -27],
];

/** Mochi's garden: a click-through strip along the bottom of the screen. */
export default function GardenView() {
  const [plants, setPlants] = useState<Plant[]>([]);

  useEffect(() => lowFpsAnimations(10), []);
  useEffect(() => {
    const off = listen<Plant[]>("garden", (e) => setPlants(e.payload));
    return () => {
      off.then((f) => f());
    };
  }, []);

  return (
    <svg className="garden" aria-hidden>
      {plants.map((p) => (
        <g key={p.id} transform={`translate(${p.x} 60)`}>
          <PlantArt plant={p} />
        </g>
      ))}
    </svg>
  );
}

function PlantArt({ plant }: { plant: Plant }) {
  const { kind, stage } = plant;
  return (
    <g className={`plant stage-${stage} kind-${kind}`}>
      {stage === "sprout" && (
        <g className="sway">
          <path className="stem" d="M0 -4 L 0 -14" />
          <path className="leaf" d="M0 -12 C -7 -16, -10 -10, -1 -10 Z" />
          <path className="leaf" d="M0 -14 C 7 -19, 10 -12, 1 -12 Z" />
        </g>
      )}
      {stage !== "seed" && stage !== "sprout" && (
        <g className="sway">
          <Grown plant={plant} />
        </g>
      )}
      <ellipse className="mound" cx="0" cy="-2" rx="15" ry="5" />
    </g>
  );
}

/** A plant past the sprout stage, drawn by kind. */
function Grown({ plant: { kind, stage, fruits, open } }: { plant: Plant }) {
  const flowering = stage === "flower" || (stage === "fruit" && fruits === 0);
  switch (kind) {
    case "strawberry":
    case "blueberry":
      return (
        <>
          <Bush />
          {flowering && (
            <>
              <Flower x={-11} y={-20} />
              <Flower x={10} y={-26} />
            </>
          )}
          {stage === "fruit" &&
            FRUIT_SPOTS.slice(0, fruits).map(([x, y]) =>
              kind === "strawberry" ? (
                <Strawberry key={`${x},${y}`} x={x} y={y} scale={0.75} />
              ) : (
                <Blueberries key={`${x},${y}`} x={x} y={y} />
              ),
            )}
        </>
      );
    case "mint":
      return (
        <>
          {[-9, 0, 9].map((x, i) => (
            <g key={x} transform={`translate(${x} ${-4 - (i === 1 ? 6 : 0)})`}>
              <path className="mint-leaf" d="M0 0 C -8 -2, -8 -12, 0 -14 C 8 -12, 8 -2, 0 0 Z" />
              <path className="vein" d="M0 -1 L 0 -12" />
            </g>
          ))}
          {flowering && <circle className="mint-flower" cx="0" cy="-24" r="2.4" />}
          {stage === "fruit" &&
            [-8, 8].slice(0, fruits).map((x) => (
              <g key={x} transform={`translate(${x} -22)`}>
                <path className="mint-leaf fresh" d="M0 0 C -5 -1, -5 -8, 0 -9 C 5 -8, 5 -1, 0 0 Z" />
              </g>
            ))}
        </>
      );
    case "sunflower": {
      const height = stage === "bush" ? 24 : 40;
      return (
        <>
          <path className="stem thick" d={`M0 -4 L 0 ${-height}`} />
          <path className="leaf" d="M0 -14 C -12 -12, -14 -22, -2 -20 Z" />
          <path className="leaf" d="M0 -22 C 12 -20, 14 -30, 2 -28 Z" />
          {stage === "flower" && <circle className="bud" cx="0" cy={-height} r="4.5" />}
          {stage === "fruit" && (
            <g transform={`translate(0 ${-height - 2})`} className="sunflower-head">
              {Array.from({ length: 12 }, (_, i) => i * 30).map((a) => (
                <ellipse key={a} className="sun-petal" cx="0" cy="-8.5" rx="2.8" ry="5" transform={`rotate(${a})`} />
              ))}
              <circle className="sun-heart" r="5.5" />
            </g>
          )}
        </>
      );
    }
    case "moonflower":
      return (
        <>
          <path className="vine" d="M0 -4 C -8 -12, 8 -18, 0 -28" />
          <path className="leaf dark" d="M-2 -10 C -12 -8, -14 -18, -3 -16 Z" />
          <path className="leaf dark" d="M2 -18 C 12 -16, 14 -26, 3 -24 Z" />
          {(stage === "flower" || (stage === "fruit" && !open)) && <path className="moon-bud" d="M0 -27 C 4 -31, 2 -37, 0 -40 C -2 -37, -4 -31, 0 -27 Z" />}
          {stage === "fruit" && open && (
            <g transform="translate(0 -33)">
              <circle className="moon-glow" r="13" />
              {[0, 72, 144, 216, 288].map((a) => (
                <ellipse key={a} className="moon-petal" cx="0" cy="-5" rx="4" ry="5.5" transform={`rotate(${a})`} />
              ))}
              <circle className="moon-heart" r="2" />
            </g>
          )}
        </>
      );
    case "pumpkin":
      return (
        <>
          <path className="vine" d="M-14 -4 C -8 -10, 6 -10, 14 -4" />
          <path className="leaf" d="M-10 -6 C -20 -10, -18 -22, -6 -14 Z" />
          <path className="leaf" d="M8 -6 C 18 -12, 20 -22, 6 -14 Z" />
          <path className="tendril" d="M14 -4 c 3 -2, 5 -6, 2 -8 c -2 -1, -3 2, -1 2" />
          {stage === "flower" && <path className="pumpkin-flower" d="M0 -10 L -4 -20 L 0 -17 L 4 -20 Z" />}
          {stage === "fruit" && (
            <g transform="translate(0 -11)">
              <ellipse className="pumpkin" rx="13" ry="10" />
              <path className="ridge" d="M-5 -9 Q -9 0 -5 9 M 5 -9 Q 9 0 5 9 M 0 -10 L 0 10" />
              <path className="stem" d="M0 -10 Q 1 -14 4 -15" />
            </g>
          )}
        </>
      );
  }
}

function Bush() {
  return (
    <>
      <path className="leaf" d="M0 -4 C -20 -6, -20 -22, -4 -18 Z" />
      <path className="leaf" d="M0 -4 C 20 -6, 20 -24, 4 -19 Z" />
      <path className="leaf" d="M0 -6 C -10 -26, 10 -34, 2 -8 Z" />
    </>
  );
}

function Blueberries({ x, y }: { x: number; y: number }) {
  return (
    <g transform={`translate(${x} ${y})`}>
      <circle className="blueberry" cx="-2.5" cy="1" r="3" />
      <circle className="blueberry" cx="2.5" cy="1" r="3" />
      <circle className="blueberry" cx="0" cy="-3" r="3" />
    </g>
  );
}

function Flower({ x, y }: { x: number; y: number }) {
  return (
    <g transform={`translate(${x} ${y})`}>
      {[0, 72, 144, 216, 288].map((a) => (
        <circle key={a} className="petal" cx={3.2 * Math.cos((a * Math.PI) / 180)} cy={3.2 * Math.sin((a * Math.PI) / 180)} r="2.4" />
      ))}
      <circle className="flower-heart" r="1.8" />
    </g>
  );
}
