/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{js,ts,jsx,tsx}"],
  darkMode: "class",
  theme: {
    extend: {
      fontFamily: {
        sans: ['"Segoe UI Variable Text"', '"Segoe UI"', "system-ui", "sans-serif"],
        display: ['"Segoe UI Variable Display"', '"Segoe UI"', "system-ui", "sans-serif"],
        mono: ['"Cascadia Code"', '"Consolas"', "monospace"],
      },
      colors: {
        accent: {
          50: "#eff6ff",
          100: "#dbeafe",
          200: "#bfdbfe",
          300: "#93c5fd",
          400: "#60a5fa",
          500: "#0078d4",
          600: "#0067c0",
          700: "#005a9e",
          800: "#004578",
          900: "#003258",
        },
      },
      boxShadow: {
        fluent: "0 2px 6px rgba(0,0,0,0.06), 0 0 1px rgba(0,0,0,0.08)",
        "fluent-lg": "0 8px 24px rgba(0,0,0,0.12), 0 0 1px rgba(0,0,0,0.1)",
      },
    },
  },
  plugins: [],
};
