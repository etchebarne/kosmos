import { useEffect, useState } from "react";
import { useFirstPaint } from "../../lib/first-paint.ts";
import { KosmosMark } from "../brand/KosmosMark.tsx";
import { TitleBar } from "../window/TitleBar.tsx";

/** How long the mark stays up once it has been painted, its entrance included. */
const HOLD = 1600;

interface WelcomeScreenProps {
  /** Called once the screen has finished leaving. */
  readonly onContinue: () => void;
}

/** The first thing a new user sees: the mark alone, before the agents setup. A click skips it. */
export function WelcomeScreen({ onContinue }: WelcomeScreenProps) {
  const painted = useFirstPaint();
  const [leaving, setLeaving] = useState(false);

  useEffect(() => {
    if (!painted) return;
    const timer = setTimeout(() => setLeaving(true), HOLD);
    return () => clearTimeout(timer);
  }, [painted]);

  return (
    // Clipped, or the scale-up on leaving overflows the window and flashes scrollbars.
    <div className="flex h-screen flex-col overflow-hidden">
      <TitleBar />
      <main
        className="flex flex-1 items-center justify-center pb-10 transition-[opacity,scale] duration-300 ease-out-strong data-leaving:scale-[1.03] data-leaving:opacity-0 motion-reduce:data-leaving:scale-100"
        data-leaving={leaving || undefined}
        onClick={() => setLeaving(true)}
        onTransitionEnd={(event) => {
          if (leaving && event.target === event.currentTarget && event.propertyName === "opacity") onContinue();
        }}
      >
        {painted && (
          <KosmosMark className="w-44 animate-in text-foreground duration-700 ease-out-strong fade-in-0 motion-safe:zoom-in-90" />
        )}
      </main>
    </div>
  );
}
