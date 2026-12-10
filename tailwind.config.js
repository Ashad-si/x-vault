/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{svelte,ts}"],
  theme: {
    extend: {
      colors: {
        bg: "#0C0E13",
        panel: "#0F1218",
        card: "#151922",
        raised: "#232836",
        border: "#2A2F3A",
        ink: "#F5F7FA",
        muted: "#8A93A6",
        violet: { DEFAULT: "#7C5CFF", hover: "#8E72FF" },
        cyanx: "#22D3EE",
      },
      fontFamily: {
        sans: ["Inter", "system-ui", "-apple-system", "Segoe UI", "sans-serif"],
      },
      borderRadius: {
        card: "12px",
        row: "8px",
        btn: "6px",
      },
      boxShadow: {
        card: "0 8px 24px rgba(0,0,0,0.35)",
        lift: "0 14px 32px rgba(0,0,0,0.45)",
      },
    },
  },
  plugins: [],
};
