// Springs as CSS: prints the lines for ui/src/styles/tokens.css.
//   node scripts/springs.mjs
// `response`: how long one swing would take, in seconds. `bounce`: 0 stops
// without swinging over, 1 never stops.
const SPRINGS = {
  press: { response: 0.3, bounce: 0.42 },
  slide: { response: 0.36, bounce: 0.24 },
  open: { response: 0.3, bounce: 0.14 },
  settle: { response: 0.4, bounce: 0 },
};

for (const [name, { response, bounce }] of Object.entries(SPRINGS)) {
  const w = (2 * Math.PI) / response;
  const damping = 1 - bounce;
  const wd = w * Math.sqrt(1 - damping ** 2);
  const at = (t) => {
    const fade = Math.exp(-damping * w * t);
    return bounce ? 1 - fade * (Math.cos(wd * t) + ((damping * w) / wd) * Math.sin(wd * t)) : 1 - fade * (1 + w * t);
  };
  // It ends where nobody can see the rest: less than 0.3 % from the goal.
  let end = 0;
  for (let t = 0; t < 2; t += 0.001) if (Math.abs(at(t) - 1) > 0.003) end = t;
  const steps = 28;
  const points = Array.from({ length: steps + 1 }, (_, i) => (i === steps ? 1 : Number(at((end * i) / steps).toFixed(3))));
  console.log(`  --time-${name}: ${Math.round(end * 100) * 10}ms;\n  --spring-${name}: linear(${points.join(', ')});`);
}
