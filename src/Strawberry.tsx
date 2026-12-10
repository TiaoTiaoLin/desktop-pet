import "./Strawberry.css";

/** A strawberry centred on (x, y), shared by the toy, the garden and Mochi's hands. */
export default function Strawberry({ x = 0, y = 0, scale = 1 }: { x?: number; y?: number; scale?: number }) {
  return (
    <g className="strawberry" transform={`translate(${x} ${y}) scale(${scale})`}>
      <path className="berry" d="M0 -6 C 8 -7, 10 3, 0 11 C -10 3, -8 -7, 0 -6 Z" />
      <g className="seeds">
        <circle cx="-3" cy="-1" r="0.8" />
        <circle cx="3" cy="0" r="0.8" />
        <circle cx="0" cy="3" r="0.8" />
        <circle cx="-2.5" cy="5" r="0.8" />
        <circle cx="2.5" cy="6" r="0.8" />
      </g>
      <path className="calyx" d="M-6 -6 L -2 -5 L 0 -9 L 2 -5 L 6 -6 L 3 -3 L 0 -5 L -3 -3 Z" />
    </g>
  );
}
