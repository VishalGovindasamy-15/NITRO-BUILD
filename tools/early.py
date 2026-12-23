"""Adapted from Freefall audio/early.py at 67d3757 under MIT.
Copyright (c) 2026 Freefall contributors. See docs/licenses/Freefall-MIT.txt.
Use a single background executor with the synchronous local PCM worker.
"""
from concurrent.futures import Future
from dataclasses import dataclass,field
from typing import Callable
import time
import numpy as np

WINDOW_MS=30
SILENCE_DBFS=-55.0


def rms_dbfs(pcm):
    x=np.frombuffer(pcm,dtype='<i2').astype(float)/32768
    return float(10*np.log10(max(1e-10,np.mean(x*x))))

@dataclass
class EarlyStats:
    started: int = 0  # early transcriptions begun
    used: int = 0  # ... whose transcript became the answer
    discarded: int = 0  # ... dropped because the speaker went on
    wait_ms: float = 0.0  # last use: how long the end of the recording still waited for the early transcript


@dataclass
class EarlyTranscriber:
    """Watches one recording as it arrives and transcribes it early.

    feed(chunk, audio) after appending `chunk` to `audio` (the whole recording
    so far); take() when the recording ends: the transcript, or None when the
    caller should transcribe the whole recording itself.
    """

    stt: Callable[[bytes], Future]
    rate: int
    pause_ms: int = 250
    margin_db: float = 12.0  # above the noise floor counts as voice
    min_db: float = -45.0  # absolute floor for voice
    after_margin_db: float = 6.0  # quiet is at most this far above the floor ...
    after_min_db: float = SILENCE_DBFS + 3.0  # ... or at most this loud
    noise_db: float = -60.0
    stats: EarlyStats = field(default_factory=EarlyStats)
    _heard: bool = False
    _silent: int = 0  # samples of quiet since the last voiced window
    _snap_len: int | None = None  # bytes of the recording the running transcription covers
    _valid: bool = False  # only quiet audio arrived after the snapshot
    _task: Future | None = None
    _rest: bytes = b""  # an incomplete window carried to the next chunk

    @property
    def _window_bytes(self) -> int:
        return max(2, int(self.rate * WINDOW_MS / 1000) * 2)

    def _level(self, window: bytes) -> str:
        """ "voice", "sound" (under the voice threshold, above the room) or "quiet"."""
        db = rms_dbfs(window)
        if db > max(self.min_db, self.noise_db + self.margin_db):
            return "voice"
        sound = db > max(self.after_min_db, self.noise_db + self.after_margin_db)
        # Before any voice the floor follows the room freely (a fan that was
        # already on); after it, only quiet moves it, so a soft last word
        # cannot lift the floor over itself.
        if not self._heard or not sound:
            self.noise_db = 0.95 * self.noise_db + 0.05 * db
        return "sound" if sound else "quiet"

    def feed(self, chunk: bytes, audio: bytes | bytearray | Callable[[], bytes]) -> None:
        """`audio` is the recording so far, or a function returning it: it is
        copied only when an early run starts."""
        data = self._rest + chunk
        step = self._window_bytes
        whole = len(data) - len(data) % step
        self._rest = data[whole:]
        for i in range(0, whole, step):
            level = self._level(data[i : i + step])
            if level == "quiet" or (level == "sound" and not self._heard):
                self._silent += step // 2
                continue
            if level == "voice":
                self._heard = True
            self._silent = 0
            if self._snap_len is not None and self._valid:
                # They went on talking, maybe softly: the early transcript is
                # incomplete.
                self._valid = False
                self.stats.discarded += 1
        if (
            self._heard
            and self._silent * 1000 >= self.pause_ms * self.rate
            and not self._valid
            and (self._task is None or self._task.done())
        ):
            self._start(audio() if callable(audio) else bytes(audio))

    def _start(self, pcm: bytes) -> None:
        self._snap_len = len(pcm)
        self._valid = True
        self.stats.started += 1
        self._task = self.stt(pcm)

    def take(self) -> str | None:
        task, valid = self._task, self._valid
        self._task, self._valid, self._snap_len = None, False, None
        if task is None:
            return None
        if not valid:
            task.cancel()
            return None
        t0 = time.perf_counter()
        try:
            text = task.result(timeout=6)
        except Exception:
            return None
        if not (text or "").strip():
            return None
        self.stats.used += 1
        self.stats.wait_ms = (time.perf_counter() - t0) * 1000
        return text
