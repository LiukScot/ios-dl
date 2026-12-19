/** Play or pause. Returns whether there was a video to toggle. */
export const togglePlayback = (video: HTMLVideoElement | null): boolean => {
  if (!video) return false;
  if (!video.paused) {
    video.pause();
    return true;
  }
  void video.play().catch((error: unknown) => {
    // Pausing again before the play settles rejects the promise it returned.
    // A file that cannot play says so in an `error` event.
    if (error instanceof DOMException && (error.name === 'AbortError' || error.name === 'NotSupportedError')) return;
    console.error('Could not play the video', error);
  });
  return true;
};
