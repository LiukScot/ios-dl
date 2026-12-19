import { Maximize, Minimize, Pause, Play, Volume2, VolumeX } from 'lucide-react';
import { useRef, useState, type CSSProperties, type ComponentProps, type RefObject } from 'react';

import { clock } from '../../lib/format';
import { t } from '../../lib/i18n';
import { togglePlayback } from './playback';
import { DOUBLE_TAP_MS, useTouchDoubleTap } from './useTouchDoubleTap';

/** How far a double tap on the left or right third goes back or forward, in seconds. */
const SKIP = 10;

/** How far along a slider is, for the filled part of its track. */
const sliderProgress = (value: number, max: number) => ({ '--progress': `${max > 0 ? (value / max) * 100 : 0}%` }) as CSSProperties;

/**
 * A <video> with the app's own control bar in place of the browser's, ported
 * from GoonCave's. It also plays a file with sound alone, over its `poster`.
 * `onFullscreen` is missing where the browser has no full screen for a page.
 */
export function VideoPlayer({
  video,
  fullscreen,
  onFullscreen,
  ...props
}: ComponentProps<'video'> & { video: RefObject<HTMLVideoElement | null>; fullscreen: boolean; onFullscreen?: () => void }) {
  const [playing, setPlaying] = useState(false);
  const [time, setTime] = useState(0);
  const [duration, setDuration] = useState(0);
  const [sound, setSound] = useState({ volume: 1, muted: false });
  // Keyed by a count, so a second skip the same way restarts the hint's fade.
  const [skip, setSkip] = useState<{ forward: boolean; count: number } | null>(null);

  // A double tap or double click on either side skips, as video apps do.
  const skipFrom = (target: HTMLVideoElement, x: number) => {
    const { left, width } = target.getBoundingClientRect();
    const at = (x - left) / width;
    if (at > 1 / 3 && at < 2 / 3) return;
    const forward = at >= 2 / 3;
    const end = Number.isFinite(target.duration) ? target.duration : Infinity;
    target.currentTime = Math.min(end, Math.max(0, target.currentTime + (forward ? SKIP : -SKIP)));
    setSkip((current) => ({ forward, count: (current?.count ?? 0) + 1 }));
  };
  const touchDoubleTapAt = useRef(-Infinity);
  const playPressed = useRef(false);
  const doubleTap = useTouchDoubleTap((event, x) => {
    touchDoubleTapAt.current = performance.now();
    skipFrom(event.currentTarget as HTMLVideoElement, x);
  });

  const audible = sound.muted ? 0 : sound.volume;
  const hear = (event: { currentTarget: HTMLVideoElement }) => {
    const { volume, muted } = event.currentTarget;
    setSound({ volume, muted });
  };

  return (
    <>
      <video
        {...props}
        ref={video}
        playsInline
        onDoubleClick={(event) => {
          // The dblclick some browsers make of a double tap already read from the touches.
          if (performance.now() - touchDoubleTapAt.current < 2 * DOUBLE_TAP_MS) return;
          skipFrom(event.currentTarget, event.clientX);
        }}
        {...doubleTap}
        onPlay={() => setPlaying(true)}
        onPause={() => setPlaying(false)}
        onDurationChange={(event) => setDuration(Number.isFinite(event.currentTarget.duration) ? event.currentTarget.duration : 0)}
        onLoadedMetadata={hear}
        onVolumeChange={hear}
        onTimeUpdate={(event) => setTime(event.currentTarget.currentTime)}
      />
      {skip && (
        <span key={skip.count} className={`video-skip-hint${skip.forward ? ' is-forward' : ''}`} aria-hidden>
          {skip.forward ? `+${SKIP} s` : `−${SKIP} s`}
        </span>
      )}
      <button
        type="button"
        className={`viewer-btn video-controls-play${playing ? ' is-playing' : ''}`}
        aria-label={t(playing ? 'viewer.pause' : 'viewer.play')}
        onPointerDown={() => {
          playPressed.current = true;
        }}
        onClick={(event) => {
          const pressed = playPressed.current;
          playPressed.current = false;
          // A tap that began on the picture while the button was hidden shows it, and the
          // browser can still send that tap's click here: only a press that began on the
          // button, or a key (detail 0), plays or pauses.
          if (!pressed && event.detail > 0) return;
          togglePlayback(video.current);
        }}
      >
        {playing ? <Pause aria-hidden /> : <Play aria-hidden />}
      </button>
      <div className={`video-controls${playing ? ' is-playing' : ''}`}>
        <span className="video-controls-time">
          {clock(time)} / {clock(duration)}
        </span>
        <input
          type="range"
          className="video-range video-controls-seek"
          aria-label={t('viewer.seek')}
          aria-valuetext={clock(time)}
          min={0}
          max={duration}
          step="any"
          value={time}
          style={sliderProgress(time, duration)}
          onChange={(event) => {
            const next = Number(event.target.value);
            setTime(next);
            if (video.current) video.current.currentTime = next;
          }}
        />
        <button
          type="button"
          className="video-controls-btn"
          aria-label={t(audible === 0 ? 'viewer.unmute' : 'viewer.mute')}
          onClick={() => {
            if (!video.current) return;
            video.current.muted = audible > 0;
            // Dragged to zero the bar mutes as well; unmuting has to bring a
            // level back, or the button changes nothing.
            if (audible === 0 && video.current.volume === 0) video.current.volume = 1;
          }}
        >
          {audible === 0 ? <VolumeX aria-hidden /> : <Volume2 aria-hidden />}
        </button>
        <input
          type="range"
          className="video-range video-controls-volume"
          aria-label={t('viewer.volume')}
          min={0}
          max={1}
          step={0.05}
          value={audible}
          style={sliderProgress(audible, 1)}
          onChange={(event) => {
            if (!video.current) return;
            video.current.volume = Number(event.target.value);
            video.current.muted = video.current.volume === 0;
          }}
        />
        {onFullscreen && (
          <button type="button" className="video-controls-btn" aria-label={t(fullscreen ? 'viewer.window' : 'viewer.fullscreen')} onClick={onFullscreen}>
            {fullscreen ? <Minimize aria-hidden /> : <Maximize aria-hidden />}
          </button>
        )}
      </div>
    </>
  );
}
