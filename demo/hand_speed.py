"""Demo do marco 5: a altura da mão controla a velocidade da música; com a
spec 006, a posição horizontal controla o timbre (esquerda abafado, direita
brilhante; --no-tone desliga); com a spec 007, a pinça polegar-indicador controla
o tom (fechada = grave, aberta = agudo; --no-pitch desliga); com a spec 008, a
altura da segunda mão controla o reverb (sem segunda mão = seco; --no-reverb desliga); com a
spec 009, a tecla c alterna a compressão (0 <-> 0,7); com a spec 010, as teclas 1/2/3
escolhem um humor (calmo, alegre, agitado) e 0 volta ao neutro automático. Os
gestos viram ajustes em cima do humor (moodulator.mood).

    python demo/hand_speed.py --music musics/i-wish-you-love.mp3            # webcam 0
    python demo/hand_speed.py --music ... --video demo/videos/mao.mp4      # vídeo

Teclas na janela: espaço pausa/retoma; q ou Esc sai; fechar a janela sai.
Nenhuma imagem é gravada nem enviada: tudo fica em memória (PRIV-001).
A lógica (altura -> velocidade) está em control.py; aqui só se junta
câmera, MediaPipe, janela e moodulator.
"""

from __future__ import annotations

import argparse
import math
import os
import statistics
import sys
import time
from pathlib import Path

# O OpenCV do pip traz o Qt só com o plugin xcb (X11). Em sessões Wayland
# (ex.: Fedora) o Qt tenta "wayland" e a janela não abre; com xcb ela roda
# pelo XWayland. setdefault: quem definir QT_QPA_PLATFORM continua mandando.
os.environ.setdefault("QT_QPA_PLATFORM", "xcb")

import cv2  # noqa: E402
import mediapipe as mp  # noqa: E402
from mediapipe.tasks.python import BaseOptions, vision  # noqa: E402

import moodulator  # noqa: E402
from moodulator.mood import MoodMachine, MoodState  # noqa: E402
from control import (  # noqa: E402
    MOOD_AUTO_KEY,
    MOOD_KEYS,
    MOOD_NEUTRAL,
    MOOD_STATES,
    HandPitchController,
    HandReverbController,
    HandRoles,
    toggle_compression,
    HandSpeedController,
    HandToneController,
    openness_to_axis,
    palm_center,
    palm_height,
    palm_x,
    pinch_openness,
)

HERE = Path(__file__).resolve().parent
MODEL = HERE / "models" / "hand_landmarker.task"
WINDOW = "moodulator - hand speed"
MAX_VOLUME = 0.8  # AUD-001: teto conservador; a visão nunca mexe no volume
RESONANCE = 1.0  # AUD-006 (006): realce moderado e fixo na demo

# Estimativas usadas no resumo de latência (não mensuráveis aqui).
CAMERA_DELAY_MS = 33.0  # ~1 quadro de exposição + driver
CORE_LATENCY_MS = 68.0  # comando -> som, medido no core (D-27)


def log(msg: str) -> None:
    print(f"[demo] {msg}", file=sys.stderr, flush=True)


def parse_args(argv=None):
    p = argparse.ArgumentParser(description="Altura da mão controla a velocidade da música.")
    p.add_argument("--music", required=True, help="arquivo de música (toca em loop)")
    src = p.add_mutually_exclusive_group()
    src.add_argument("--camera", type=int, default=0, help="índice da webcam (padrão 0)")
    src.add_argument("--video", help="arquivo de vídeo no lugar da câmera")
    p.add_argument("--loop-video", action="store_true", help="recomeça o vídeo no fim")
    p.add_argument("--timing", action="store_true", help="mede as etapas e mostra resumo")
    p.add_argument(
        "--no-tone", action="store_true", help="desliga o eixo horizontal (timbre fica no original)"
    )
    p.add_argument(
        "--no-pitch", action="store_true", help="desliga a pinça (tom fica no original)"
    )
    p.add_argument(
        "--no-reverb", action="store_true", help="desliga a segunda mão (reverb fica 0)"
    )
    return p.parse_args(argv)


def open_source(args):
    """Abre a câmera ou o vídeo. Devolve (cap, fps) ou (None, motivo)."""
    if args.video:
        if not Path(args.video).is_file():
            return None, f"vídeo não encontrado: {args.video}"
        cap = cv2.VideoCapture(args.video)
    else:
        cap = cv2.VideoCapture(args.camera, cv2.CAP_V4L2)
        # MJPG (comprimido): menos banda USB que o vídeo cru (YUYV); a maioria
        # das webcams só dá 30 fps em 640x480 assim. Precisa vir antes do tamanho.
        cap.set(cv2.CAP_PROP_FOURCC, cv2.VideoWriter_fourcc(*"MJPG"))
        cap.set(cv2.CAP_PROP_FRAME_WIDTH, 640)
        cap.set(cv2.CAP_PROP_FRAME_HEIGHT, 480)
    if not cap.isOpened():
        cap.release()
        what = args.video or f"câmera {args.camera} (/dev/video{args.camera})"
        return None, f"não consegui abrir {what}"
    fps = cap.get(cv2.CAP_PROP_FPS)
    return cap, fps if fps and fps > 1 else 30.0


def create_landmarker():
    opts = vision.HandLandmarkerOptions(
        base_options=BaseOptions(model_asset_path=str(MODEL)),
        running_mode=vision.RunningMode.VIDEO,
        # Até duas mãos (008): a principal e a segunda; papéis estáveis em HandRoles.
        num_hands=2,
        min_hand_detection_confidence=0.5,
        min_hand_presence_confidence=0.5,
        min_tracking_confidence=0.5,
    )
    return vision.HandLandmarker.create_from_options(opts)


class Timing:
    """Tempos por etapa (só números, sem imagem) e velocidades pedidas."""

    STAGES = ("read", "detect", "send", "total")

    def __init__(self):
        self.ms = {s: [] for s in self.STAGES}
        self.speeds: list[tuple[float, float]] = []  # (t, velocidade)
        self.tones: list[tuple[float, float]] = []  # (t, timbre)
        self.pitches: list[tuple[float, float]] = []  # (t, tom)
        self.reverbs: list[tuple[float, float]] = []  # (t, reverb)

    def add(self, stage: str, seconds: float) -> None:
        self.ms[stage].append(seconds * 1000.0)

    def report(self) -> None:
        print("\n== timing (ms)          p50      p95      max      n")
        for s in self.STAGES:
            v = sorted(self.ms[s])
            if not v:
                continue
            p95 = v[min(len(v) - 1, int(0.95 * len(v)))]
            print(f"   {s:<18} {statistics.median(v):8.1f} {p95:8.1f} {v[-1]:8.1f} {len(v):6d}")
        tot = self.ms["total"]
        if tot:
            p50 = statistics.median(tot)
            est = CAMERA_DELAY_MS + p50 + CORE_LATENCY_MS
            print(
                f"   quadro->comando p50 {p50:.1f} ms (+{CAMERA_DELAY_MS:.0f} câmera, estimado) = "
                f"{p50 + CAMERA_DELAY_MS:.1f} ms (SC-003: <= 100)"
            )
            print(f"   mão->som estimado: {est:.0f} ms (+{CORE_LATENCY_MS:.0f} ms do core, D-27)")
        # Velocidade em cada segundo inteiro do tempo da fonte (para SC-007).
        marks, nxt = [], 0.0
        for t, sp in self.speeds:
            if t >= nxt:
                marks.append(f"{sp:.2f}")
                nxt += 1.0
        print("   velocidade a cada 1 s:", " ".join(marks))
        marks, nxt = [], 0.0
        for t, tone in self.tones:
            if t >= nxt:
                marks.append(f"{tone:+.2f}")
                nxt += 1.0
        print("   timbre a cada 1 s:    ", " ".join(marks))
        marks, nxt = [], 0.0
        for t, pitch in self.pitches:
            if t >= nxt:
                marks.append(f"{pitch:.2f}")
                nxt += 1.0
        print("   tom a cada 1 s:       ", " ".join(marks))
        marks, nxt = [], 0.0
        for t, reverb in self.reverbs:
            if t >= nxt:
                marks.append(f"{reverb:.2f}")
                nxt += 1.0
        print("   reverb a cada 1 s:    ", " ".join(marks))


def send(mood, speed, tone, pitch, reverb, compression):
    """Gestos -> ajustes sobre o humor atual; a máquina envia ao player (010)."""
    mood.adjust("speed", speed)
    mood.adjust("tone", tone)
    mood.adjust("pitch", pitch)
    mood.adjust("reverb", reverb)
    mood.adjust("compression", compression)
    mood.update()


def draw_hud(
    frame,
    *,
    mirror,
    source_label,
    center,
    second_center,
    confidence,
    ctl,
    speed,
    tone,
    tone_on,
    pitch,
    pitch_on,
    reverb,
    reverb_on,
    status,
    mood_status,
    notice,
):
    h_img, w_img = frame.shape[:2]
    green, red, white, yellow = (80, 200, 80), (40, 40, 230), (255, 255, 255), (0, 210, 255)
    blue = (230, 150, 40)

    # Indicador de captura sempre visível (PRIV-002).
    cv2.circle(frame, (w_img - 150, 28), 9, red, -1)
    cv2.putText(frame, source_label, (w_img - 135, 35), cv2.FONT_HERSHEY_SIMPLEX, 0.7, red, 2)

    # Mão principal "1" (verde) e segunda "2" (azul).
    for c, color, label in ((center, green, "1"), (second_center, blue, "2")):
        if c is None:
            continue
        x, y = c
        if mirror:
            x = 1.0 - x
        px, py = int(x * w_img), int(y * h_img)
        cv2.circle(frame, (px, py), 14, color, 3)
        cv2.putText(frame, label, (px - 6, py + 6), cv2.FONT_HERSHEY_SIMPLEX, 0.6, color, 2)

    # Barra de reverb à esquerda: 0 embaixo, 1 em cima.
    top, bottom, rx = 60, h_img - 30, 20
    if reverb_on:
        cv2.rectangle(frame, (rx - 8, top + 200), (rx + 8, bottom), white, 1)
        rlevel = int(bottom - reverb * (bottom - top - 200))
        cv2.rectangle(frame, (rx - 7, rlevel), (rx + 7, bottom - 1), blue, -1)

    # Barra de altura à direita: 0 embaixo, 1 em cima.
    top, bottom, bx = 60, h_img - 30, w_img - 30
    cv2.rectangle(frame, (bx - 8, top), (bx + 8, bottom), white, 1)
    level = int(bottom - ctl.height * (bottom - top))
    cv2.rectangle(frame, (bx - 7, level), (bx + 7, bottom - 1), green, -1)

    # Barra de timbre embaixo: -1 (esquerda, abafado) .. +1 (direita, brilhante).
    left, right, by = 30, w_img - 60, h_img - 18
    mid = (left + right) // 2
    cv2.rectangle(frame, (left, by - 6), (right, by + 6), white, 1)
    cv2.line(frame, (mid, by - 9), (mid, by + 9), white, 1)
    tx = int(mid + tone * (right - mid))
    cv2.rectangle(frame, (min(mid, tx), by - 5), (max(mid, tx), by + 5), yellow, -1)

    lines = [
        f"hand: {'yes' if ctl.hand_visible else 'NO HAND'}"
        + (f"  conf {confidence:.2f}" if confidence is not None else ""),
        f"height {ctl.height:.2f}",
        f"speed {speed:.2f} (now {status.speed:.2f})",
        (f"tone {tone:+.2f} (now {status.tone:+.2f})" if tone_on else "tone off (--no-tone)"),
        (
            f"pitch x{pitch:.2f} ({12 * math.log2(pitch):+.0f} st, now x{status.pitch:.2f})"
            if pitch_on
            else "pitch off (--no-pitch)"
        ),
        (
            f"reverb {reverb:.2f} (now {status.reverb:.2f})"
            + ("" if second_center is not None else "  [no 2nd hand]")
            if reverb_on
            else "reverb off (--no-reverb)"
        ),
        (
            f"comp {status.compression_target:.2f} (now {status.compression:.2f})"
            f" GR {status.compression_reduction_db:.1f} dB  lim {status.limiter_reduction_db:.1f} dB"
        ),
        (
            f"mood {mood_status.state} ({'manual' if mood_status.manual else 'auto'})"
            + ("" if mood_status.transition >= 1.0 else f" {mood_status.transition * 100:.0f}%")
        ),
        f"player {repr(status.state).split('.')[-1]}",
        "space: pause  c: comp  1/2/3: mood  0: auto  q: quit",
    ]
    if notice:
        lines.insert(0, notice)
    cv2.rectangle(frame, (8, 8), (460, 18 + 26 * len(lines)), (0, 0, 0), -1)
    for i, text in enumerate(lines):
        color = yellow if (notice and i == 0) or text.startswith("hand: NO") else white
        cv2.putText(frame, text, (16, 32 + 26 * i), cv2.FONT_HERSHEY_SIMPLEX, 0.6, color, 1)


def run(args) -> int:
    if not MODEL.is_file():
        log(f"modelo não encontrado: {MODEL}; rode: bash demo/get_model.sh")
        return 2

    cap, fps_or_reason = open_source(args)
    if cap is None:
        log(fps_or_reason)
        return 2
    fps = fps_or_reason

    try:
        landmarker = create_landmarker()
    except (OSError, RuntimeError, ValueError) as e:
        cap.release()
        log(f"não consegui iniciar o detector de mão: {e}")
        if "libGLES" in str(e):
            log("instale a biblioteca do sistema: sudo apt install libgles2")
        return 2

    try:
        player = moodulator.Player.open_with(
            args.music,
            moodulator.PlayerOptions(max_volume=MAX_VOLUME, looping=True, resonance=RESONANCE),
        )
    except moodulator.MoodulatorError as e:
        cap.release()
        landmarker.close()
        log(f"não consegui abrir a música: {e}")
        return 2

    timing = Timing() if args.timing else None
    # Máquina de estados (010): os humores dão a base; os gestos, o ajuste.
    mood = MoodMachine(
        player, [MoodState(name, **values) for name, values in MOOD_STATES.items()], MOOD_NEUTRAL
    )
    compression = 0.0  # ajuste da tecla c (0 ou 0,7)
    ctl = HandSpeedController()
    tone_ctl = HandToneController()
    tone_on = not args.no_tone
    pitch_ctl = HandPitchController()
    pitch_on = not args.no_pitch
    reverb_ctl = HandReverbController()
    reverb_on = not args.no_reverb
    roles = HandRoles()
    is_video = args.video is not None
    mirror = not is_video  # câmera espelhada só na exibição (como um espelho)
    source_label = "VIDEO" if is_video else "CAMERA ON"

    frame_idx = 0  # vídeo: tempo = quadro / fps (determinístico, SC-007)
    video_offset = 0.0  # vídeo em loop: o tempo continua crescendo
    wall0 = time.monotonic()
    last_ms = -1
    camera_failed = False
    device_lost = False
    speed = 1.0
    tone = 0.0
    pitch = 1.0

    player.play()
    log("rodando; espaço pausa/retoma, q ou Esc sai")
    try:
        while True:
            r0 = time.perf_counter()
            ok, frame = cap.read()
            r1 = time.perf_counter()

            if not ok:
                if is_video:
                    if not args.loop_video:
                        log("fim do vídeo")
                        break
                    video_offset += frame_idx / fps
                    frame_idx = 0
                    cap.set(cv2.CAP_PROP_POS_FRAMES, 0)
                    continue
                # Câmera travou/sumiu: trata como sem mão e continua tentando.
                if not camera_failed:
                    log("câmera parou de entregar quadros; voltando ao normal")
                    camera_failed = True
                now = time.monotonic() - wall0
                speed = ctl.update(now, None)
                tone = tone_ctl.update(now, None) if tone_on else 0.0
                pitch = pitch_ctl.update(now, None) if pitch_on else 1.0
                reverb = reverb_ctl.update(now, None) if reverb_on else 0.0
                if not device_lost:
                    send(mood, speed, tone, pitch, reverb, compression)
                time.sleep(0.03)
                if cv2.waitKey(1) & 0xFF in (ord("q"), 27):
                    break
                continue
            if camera_failed:
                log("câmera voltou")
                camera_failed = False

            if is_video:
                t = video_offset + frame_idx / fps
                frame_idx += 1
                # Toca o vídeo no ritmo real, como seria ao vivo.
                ahead = t - (time.monotonic() - wall0)
                if ahead > 0:
                    time.sleep(ahead)
            else:
                t = time.monotonic() - wall0

            # Início do "quadro -> comando" (depois da espera do vídeo).
            f0 = time.perf_counter()

            # O MediaPipe exige timestamps estritamente crescentes.
            ts_ms = max(int(t * 1000), last_ms + 1)
            last_ms = ts_ms

            d0 = time.perf_counter()
            rgb = cv2.cvtColor(frame, cv2.COLOR_BGR2RGB)
            result = landmarker.detect_for_video(
                mp.Image(image_format=mp.ImageFormat.SRGB, data=rgb), ts_ms
            )
            d1 = time.perf_counter()

            h = x = pinch = center = confidence = None
            h2 = second_center = None
            hands = result.hand_landmarks or []
            main_i, second_i = roles.update(palm_center(hand) for hand in hands)
            if main_i is not None:
                hand = hands[main_i]
                h = palm_height(hand)
                # Câmera: como a pessoa vê na janela espelhada (esquerda dela = esquerda).
                x = palm_x(hand, mirrored=mirror)
                pinch = openness_to_axis(pinch_openness(hand))
                center = palm_center(hand)
                if result.handedness and len(result.handedness) > main_i:
                    confidence = result.handedness[main_i][0].score
            if second_i is not None:
                h2 = palm_height(hands[second_i])
                second_center = palm_center(hands[second_i])

            speed = ctl.update(t, h)
            tone = tone_ctl.update(t, x) if tone_on else 0.0
            pitch = pitch_ctl.update(t, pinch) if pitch_on else 1.0
            reverb = reverb_ctl.update(t, h2) if reverb_on else 0.0
            status = player.status()
            if status.state == moodulator.PlaybackState.DeviceLost:
                if not device_lost:
                    log("dispositivo de áudio perdido; parei de enviar comandos")
                device_lost = True
            if not device_lost:
                send(mood, speed, tone, pitch, reverb, compression)
            s1 = time.perf_counter()

            if timing:
                timing.add("read", r1 - r0)
                timing.add("detect", d1 - d0)
                timing.add("send", s1 - d1)
                timing.add("total", s1 - f0)
                timing.speeds.append((t, speed))
                timing.tones.append((t, tone))
                timing.pitches.append((t, pitch))
                timing.reverbs.append((t, reverb))

            view = cv2.flip(frame, 1) if mirror else frame
            notice = "DEVICE LOST" if device_lost else None
            draw_hud(
                view,
                mirror=mirror,
                source_label=source_label,
                center=center,
                second_center=second_center if reverb_on else None,
                confidence=confidence,
                ctl=ctl,
                speed=speed,
                tone=tone,
                tone_on=tone_on,
                pitch=pitch,
                pitch_on=pitch_on,
                reverb=reverb,
                reverb_on=reverb_on,
                status=status,
                mood_status=mood.status(),
                notice=notice,
            )
            cv2.imshow(WINDOW, view)

            key = cv2.waitKey(1) & 0xFF
            if key in (ord("q"), 27):
                break
            if key == ord(" "):
                st = player.status().state
                if st == moodulator.PlaybackState.Playing:
                    player.pause()
                elif st == moodulator.PlaybackState.Paused:
                    player.play()
            if key == ord("c") and not device_lost:
                # Tecla c (009): alterna a compressão 0 <-> 0,7 (ajuste sobre o humor, 010).
                compression = toggle_compression(compression)
            if not device_lost and chr(key) in MOOD_KEYS:
                # Teclas 1/2/3 (010): força um humor (modo manual).
                mood.go(MOOD_KEYS[chr(key)])
                log(f"humor: {mood.state} (manual)")
            if not device_lost and chr(key) == MOOD_AUTO_KEY:
                mood.go(MOOD_NEUTRAL)
                mood.release()
                log("humor: neutro (automático)")
            if cv2.getWindowProperty(WINDOW, cv2.WND_PROP_VISIBLE) < 1:
                break
    except KeyboardInterrupt:
        log("Ctrl+C")
    finally:
        player.stop()
        cap.release()
        landmarker.close()
        cv2.destroyAllWindows()
        cv2.waitKey(1)

    if timing:
        timing.report()
    return 0


def main(argv=None) -> int:
    return run(parse_args(argv))


if __name__ == "__main__":
    sys.exit(main())
