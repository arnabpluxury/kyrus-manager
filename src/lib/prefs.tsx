import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from "react";

export type ThemeMode = "dark" | "light";

export type Prefs = {
  theme: ThemeMode;
  compactNav: boolean;
  sidebarCollapsed: boolean;
  reduceMotion: boolean;
};

const DEFAULTS: Prefs = {
  theme: "dark",
  compactNav: false,
  sidebarCollapsed: false,
  reduceMotion: false,
};

const KEY = "kyrus.prefs.v2";

type PrefsApi = Prefs & {
  setTheme: (t: ThemeMode) => void;
  toggleTheme: () => void;
  setCompactNav: (v: boolean) => void;
  setSidebarCollapsed: (v: boolean) => void;
  toggleSidebar: () => void;
  setReduceMotion: (v: boolean) => void;
  open: boolean;
  setOpen: (v: boolean) => void;
};

const PrefsContext = createContext<PrefsApi | null>(null);

function load(): Prefs {
  try {
    const raw = localStorage.getItem(KEY);
    if (!raw) return { ...DEFAULTS };
    return { ...DEFAULTS, ...JSON.parse(raw) };
  } catch {
    return { ...DEFAULTS };
  }
}

function applyDom(p: Prefs) {
  const root = document.documentElement;
  root.setAttribute("data-theme", p.theme);
  root.classList.toggle("compact-nav", p.compactNav);
  root.classList.toggle("reduce-motion", p.reduceMotion);
  root.style.colorScheme = p.theme;
}

export function PrefsProvider({ children }: { children: ReactNode }) {
  const [prefs, setPrefs] = useState<Prefs>(() => load());
  const [open, setOpen] = useState(false);

  useEffect(() => {
    applyDom(prefs);
    try {
      localStorage.setItem(KEY, JSON.stringify(prefs));
    } catch {
      /* ignore */
    }
  }, [prefs]);

  const setTheme = useCallback((theme: ThemeMode) => {
    setPrefs((p) => ({ ...p, theme }));
  }, []);

  const toggleTheme = useCallback(() => {
    setPrefs((p) => ({ ...p, theme: p.theme === "dark" ? "light" : "dark" }));
  }, []);

  const toggleSidebar = useCallback(() => {
    setPrefs((p) => ({ ...p, sidebarCollapsed: !p.sidebarCollapsed }));
  }, []);

  const value = useMemo<PrefsApi>(
    () => ({
      ...prefs,
      setTheme,
      toggleTheme,
      setCompactNav: (compactNav) => setPrefs((p) => ({ ...p, compactNav })),
      setSidebarCollapsed: (sidebarCollapsed) => setPrefs((p) => ({ ...p, sidebarCollapsed })),
      toggleSidebar,
      setReduceMotion: (reduceMotion) => setPrefs((p) => ({ ...p, reduceMotion })),
      open,
      setOpen,
    }),
    [prefs, setTheme, toggleTheme, toggleSidebar, open],
  );

  return <PrefsContext.Provider value={value}>{children}</PrefsContext.Provider>;
}

export function usePrefs() {
  const ctx = useContext(PrefsContext);
  if (!ctx) throw new Error("usePrefs must be within PrefsProvider");
  return ctx;
}
