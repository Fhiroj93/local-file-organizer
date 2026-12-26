import { useCallback, useEffect, useState } from "react";
import { api, isDemo, type Settings } from "./api";
import Duplicates from "./views/Duplicates";
import History from "./views/History";
import Rules from "./views/Rules";
import Storage from "./views/Storage";
import Tidy from "./views/Tidy";
import { count } from "./util";

const TABS = ["Tidy up", "Duplicates", "Storage", "Rules", "History"] as const;
export type Busy = (label: string, job: () => Promise<void>) => Promise<void>;
export interface ViewProps { folder: string; settings: Settings; save(s: Settings): Promise<void>; run: Busy; busy: string; say(text: string): void }

export default function App() {
  const [tab, setTab] = useState<(typeof TABS)[number]>("Tidy up");
  const [folder, setFolder] = useState("");
  const [settings, setSettings] = useState<Settings | null>(null);
  const [busy, setBusy] = useState("");
  const [error, setError] = useState("");
  const [note, setNote] = useState("");
  const [watching, setWatching] = useState(false);

  const run = useCallback<Busy>(async (label, job) => {
    setBusy(label); setError(""); setNote("");
    try { await job(); } catch (e) { setError(String(e instanceof Error ? e.message : e)); } finally { setBusy(""); }
  }, []);

  useEffect(() => {
    run("Starting…", async () => {
      let s: Settings;
      try { s = await api.loadSettings(); } catch (e) { s = { rules: [], includeSubfolders: false, groupByYear: false, skipCategories: ["Other"], minAgeMinutes: 60 }; setError(`${e} Defaults are used until you save again.`); }
      setSettings(s);
      setFolder((await api.downloads()) ?? "");
    });
    const subs = [
      api.onTidied((o) => setNote(`${count(o.moved, "new file")} tidied. You can undo this in History.`)),
      api.onWatchStopped((why) => { setWatching(false); setError(`Keep tidy has stopped. ${why}`); }),
    ];
    return () => subs.forEach((s) => s.then((off) => off()));
  }, [run]);

  const save = useCallback(async (s: Settings) => { await api.saveSettings(s); setSettings(s); }, []);
  const choose = () => run("Choosing a folder…", async () => { const f = await api.pickFolder(); if (f) { if (watching) { await api.watch(null); setWatching(false); } setFolder(f); } });
  const toggleWatch = () => run("", async () => { await api.watch(watching ? null : folder); setWatching(!watching); if (!watching) setNote(`New files will be tidied once they are ${settings?.minAgeMinutes} minutes old, while this app is open.`); });

  const props = settings && { folder, settings, save, run, busy, say: setNote };
  return (
    <div className="app">
      <header>
        <div className="where"><span>Organizing</span><strong title={folder}>{folder || "No folder chosen"}</strong></div>
        <button className="light" onClick={choose} disabled={!!busy}>Choose folder</button>
        <label className="switch"><input type="checkbox" role="switch" checked={watching} disabled={!folder} onChange={toggleWatch} /><span aria-hidden="true" />Keep tidy</label>
      </header>
      <div className="tabs" role="tablist" aria-label="Sections" onKeyDown={(e) => { const d = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0; if (d) { const n = TABS[(TABS.indexOf(tab) + d + TABS.length) % TABS.length]; setTab(n); document.getElementById(`tab-${n}`)?.focus(); } }}>
        {TABS.map((t) => <button key={t} id={`tab-${t}`} role="tab" aria-selected={t === tab} aria-controls="panel" tabIndex={t === tab ? 0 : -1} onClick={() => { setTab(t); setError(""); setNote(""); }}>{t}</button>)}
      </div>
      <main id="panel" role="tabpanel" aria-labelledby={`tab-${tab}`}>
        {isDemo && <p className="demo">Demo with made-up files. A website can't move files on your computer, so <a href="https://github.com/Fhiroj93/local-file-organizer/releases/latest" target="_blank" rel="noreferrer">download the desktop app</a> to organize real ones.</p>}
        {error && <p className="error" role="alert">{error}</p>}
        <p className="note" role="status">{busy || note}</p>
        {!folder && !busy && <div className="empty"><h1>Choose a folder to start</h1><p>Downloads and Desktop are good places to begin. You see every change before it happens.</p><button className="primary" onClick={choose}>Choose folder</button></div>}
        {folder && props && <div key={tab + folder} className="view">{tab === "Tidy up" ? <Tidy {...props} /> : tab === "Duplicates" ? <Duplicates {...props} /> : tab === "Storage" ? <Storage {...props} /> : tab === "Rules" ? <Rules {...props} /> : <History {...props} />}</div>}
      </main>
    </div>
  );
}
