# Website screenshots

Renders the real `App` and `SpotlightWindow` components in a browser, with the Tauri backend replaced by sample data (`mockIPC`). The website uses these screenshots, so they always show the current UI.

1. Start Vite: `npx vite --port 1420`
2. Open one of these pages, at the window size shown:
   - Spotlight, 1000×620: `http://localhost:1420/scripts/screenshots/shots.html?view=spotlight&q=how%20do%20I%20fix%20a%20leaking%20sink`
   - Spotlight, keyword search, 1000×620: `...shots.html?view=spotlight&q=INV-2291`
   - Dashboard while indexing, 1280×800: `...shots.html?view=dashboard&q=how%20do%20I%20fix%20a%20leaking%20sink`
3. Take a 2× screenshot. Headless Edge works:
   ```bash
   msedge --headless=new --force-device-scale-factor=2 --window-size=1000,620 \
     --virtual-time-budget=9000 --screenshot=spot.png "<url>"
   ```
4. Crop, convert to WebP, and copy into the website's `src/assets/screens/`.

The sample files, results and previews are in `shots.tsx`.
