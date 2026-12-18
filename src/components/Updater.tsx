import { useEffect, useState } from "react";

type Phase = { kind: "idle" } | { kind: "downloading"; version: string; pct: number | null } | { kind: "restarting"; version: string };

const inTauri = () => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/**
 * Checks GitHub for a newer build when the app starts, then every 6 hours (the app
 * lives in the tray for days). If there is one, it is downloaded, installed and the
 * app restarts on it, with no click needed.
 * Offline or no update: nothing shows.
 */
export function Updater() {
  const [phase, setPhase] = useState<Phase>({ kind: "idle" });

  useEffect(() => {
    if (!inTauri()) return;
    let cancelled = false;
    let running = false;
    const run = async () => {
      if (running) return;
      running = true;
      try {
        const { check } = await import("@tauri-apps/plugin-updater");
        const { relaunch } = await import("@tauri-apps/plugin-process");
        const update = await check();
        if (!update || cancelled) return;
        let total = 0;
        let got = 0;
        setPhase({ kind: "downloading", version: update.version, pct: null });
        await update.downloadAndInstall((e) => {
          if (e.event === "Started") total = e.data.contentLength ?? 0;
          if (e.event === "Progress") {
            got += e.data.chunkLength;
            setPhase({ kind: "downloading", version: update.version, pct: total ? Math.round((got / total) * 100) : null });
          }
        });
        setPhase({ kind: "restarting", version: update.version });
        await relaunch();
      } catch (e) {
        console.warn("Update check failed", e);
        setPhase({ kind: "idle" });
      }
      running = false;
    };
    void run();
    const timer = window.setInterval(() => void run(), 6 * 60 * 60 * 1000);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, []);

  if (phase.kind === "idle") return null;
  return (
    <div className="update-veil" role="status" aria-live="polite">
      <div className="panel col gap-14" style={{ width: 360 }}>
        <p className="eb">Update</p>
        <h2 className="h2">Installing version {phase.version}</h2>
        <div className="track" style={{ height: 8 }}>
          <div className="fill" style={{ width: phase.kind === "restarting" ? "100%" : `${phase.pct ?? 8}%`, transition: "width .2s" }} />
        </div>
        <span className="mu small">{phase.kind === "restarting" ? "Restarting Discord Pilot…" : "The app restarts on its own when it is done."}</span>
      </div>
    </div>
  );
}
