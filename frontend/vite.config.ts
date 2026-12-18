import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react';
import { defineConfig } from 'vitest/config';

export default defineConfig({
  plugins: [react(), tailwindcss()],
  server: {
    // The API runs on its own port in development (cargo run); the page
    // talks to the host it was loaded from, so a phone on the LAN works too.
    proxy: { '/api': process.env.ONE_DL_API ?? 'http://127.0.0.1:8080' }
  },
  test: {
    environment: 'happy-dom',
    include: ['src/**/*.test.{ts,tsx}']
  }
});
