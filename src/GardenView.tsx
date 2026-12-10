import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import Strawberry from "./Strawberry";
import { lowFpsAnimations } from "./lowFps";
import "./Garden.css";

type Stage = "seed" | "sprout" | "bush" | "flower" | "fruit";
type Plant = { id: number; x: number; stage: Stage; fruits: number };

/** Where ripe strawberries hang on a bush. */
const BERRY_SPOTS = [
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
          <PlantArt stage={p.stage} fruits={p.fruits} />
        </g>
      ))}
    </svg>
  );
}

function PlantArt({ stage, fruits }: { stage: Stage; fruits: number }) {
  const grown = stage === "bush" || stage === "flower" || stage === "fruit";
  return (
    <g className={`plant stage-${stage}`}>
      {stage !== "seed" && (
        <g className="sway">
          {!grown && (
            <>
              <path className="stem" d="M0 -4 L 0 -14" />
              <path className="leaf" d="M0 -12 C -7 -16, -10 -10, -1 -10 Z" />
              <path className="leaf" d="M0 -14 C 7 -19, 10 -12, 1 -12 Z" />
            </>
          )}
          {grown && (
            <>
              <path className="leaf" d="M0 -4 C -20 -6, -20 -22, -4 -18 Z" />
              <path className="leaf" d="M0 -4 C 20 -6, 20 -24, 4 -19 Z" />
              <path className="leaf" d="M0 -6 C -10 -26, 10 -34, 2 -8 Z" />
            </>
          )}
          {(stage === "flower" || (stage === "fruit" && fruits === 0)) && (
            <>
              <Flower x={-11} y={-20} />
              <Flower x={10} y={-26} />
            </>
          )}
          {stage === "fruit" &&
            BERRY_SPOTS.slice(0, fruits).map(([x, y]) => <Strawberry key={`${x},${y}`} x={x} y={y} scale={0.75} />)}
        </g>
      )}
      <ellipse className="mound" cx="0" cy="-2" rx="15" ry="5" />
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
