import { Gloss, Shade } from "./Shading";
import "./Strawberry.css";

/** A strawberry centred on (x, y), shared by the toy, the garden and Mochi's hands. */
export default function Strawberry({ x = 0, y = 0, scale = 1 }: { x?: number; y?: number; scale?: number }) {
  return (
    <g className="strawberry" transform={`translate(${x} ${y}) scale(${scale})`}>
      <path className="berry" d="M0 -6 C 8 -7, 10 3, 0 11 C -10 3, -8 -7, 0 -6 Z" />
      <Shade d="M4.8 -4 C 6.500 2, 3 7.500, 0 11 C -2.200 9.400, -4 7.500, -5.300 5.400 C 0.500 6, 4.600 3, 4.800 -4 Z" />
      <Gloss d="M-4.600 0.500 C -4.800 -1.500, -4.400 -3, -3.300 -3.900" w={1.300} />
      <g className="seeds">
        <circle cx="-3" cy="-1" r="0.8" />
        <circle cx="3" cy="0" r="0.8" />
        <circle cx="0" cy="3" r="0.8" />
        <circle cx="-2.5" cy="5" r="0.8" />
        <circle cx="2.5" cy="6" r="0.8" />
      </g>
      <path className="calyx" d="M0 -5 C -2 -1.500, -4 -2, -4.500 -3.500 C -6.500 -3.500, -7 -5.500, -6.500 -6.500 C -4.500 -7.800, -2 -7.200, 0 -6 C 2 -7.200, 4.500 -7.800, 6.500 -6.500 C 7 -5.500, 6.500 -3.500, 4.500 -3.500 C 4 -2, 2 -1.500, 0 -5 Z" />
      <path className="calyx" d="M-0.900 -6 Q -0.500 -9.500 1.800 -10.800 L 2.600 -9.600 Q 1 -8.500 0.900 -6 Z" />
    </g>
  );
}
