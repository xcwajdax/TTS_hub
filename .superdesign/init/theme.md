# Theme

## Compact token summary

- Product: dense Windows-first desktop creative tool, dark by default.
- Font: `ui-sans-serif, system-ui, -apple-system, "Segoe UI", Roboto, sans-serif`.
- Background: `15 17 21`; panel: `23 26 33`; elevated panel: `31 35 44`; border: `42 47 58`.
- Primary accent: violet `124 92 255`; secondary accent: cyan `34 211 238`.
- Text: `230 232 238`; heading: `243 244 247`; muted: `138 147 166`.
- Radius language: mostly 4–8 px; restrained shadows; accent glow only for current/playing state.
- Tailwind maps semantic colors (`bg`, `panel`, `panel2`, `border`, `accent`, `accent2`, `muted`, `ink`, `heading`) to CSS variables.

## Raw source — `tailwind.config.js`

```js
/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  theme: { extend: { colors: {
    bg: "rgb(var(--color-bg) / <alpha-value>)", panel: "rgb(var(--color-panel) / <alpha-value>)",
    panel2: "rgb(var(--color-panel2) / <alpha-value>)", border: "rgb(var(--color-border) / <alpha-value>)",
    accent: "rgb(var(--color-accent) / <alpha-value>)", accent2: "rgb(var(--color-accent2) / <alpha-value>)",
    muted: "rgb(var(--color-muted) / <alpha-value>)", ink: "rgb(var(--color-text) / <alpha-value>)",
    heading: "rgb(var(--color-text-heading) / <alpha-value>)",
  } } }, plugins: [],
};
```

## Raw source — core variables from `src/styles.css`

```css
:root, [data-skin="vibelife"] {
  color-scheme: dark;
  --color-bg: 15 17 21; --color-panel: 23 26 33; --color-panel2: 31 35 44;
  --color-border: 42 47 58; --color-accent: 124 92 255; --color-accent2: 34 211 238;
  --color-muted: 138 147 166; --color-text: 230 232 238; --color-text-heading: 243 244 247;
  --color-text-muted: 200 204 214; --color-bg-deep: 11 13 18; --color-code-bg: 26 30 39;
  --color-scrollbar-hover: 58 65 80; --color-text-preview: 200 208 224;
  --font-ui: ui-sans-serif, system-ui, -apple-system, "Segoe UI", Roboto, sans-serif;
  --glow-accent: 0 0 12px rgb(124 92 255 / 0.25);
  --glow-current: 0 0 0 1px rgb(124 92 255 / 0.45), 0 0 18px rgb(124 92 255 / 0.2);
  --glow-playing: 0 0 0 1px rgb(34 211 238 / 0.65), 0 0 22px rgb(34 211 238 / 0.28);
  --gradient-primary: linear-gradient(135deg, rgb(124 92 255) 0%, rgb(34 211 238) 100%);
}
html, body, #root { height: 100%; margin: 0; background: rgb(var(--color-bg)); color: rgb(var(--color-text)); font-family: var(--font-ui); overflow: hidden; }
```

