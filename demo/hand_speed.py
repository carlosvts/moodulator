"""Demo: a pose da mão escolhe o humor da música (D-50).

Uma mão, um tipo de gesto. O reconhecedor de gestos do MediaPipe dá um rótulo
com confiança a cada quadro; a pose vira uma estimativa para a máquina de
estados de humor (moodulator.mood, spec 010), que só troca com estimativa
firme, segura cada humor por um tempo mínimo e faz a transição em 2 s:

    punho -> calmo   polegar para cima -> alegre   paz (V) -> agitado
    palma aberta -> neutro   sem mão -> neutro depois de ~2 s

    python demo/hand_speed.py --music musics/i-wish-you-love.mp3            # webcam 0
    python demo/hand_speed.py --music ... --video demo/videos/mao.mp4      # vídeo

Teclas na janela: espaço pausa/retoma; c liga/desliga a compressão; 1/2/3
forçam um humor (modo manual) e 0 volta ao neutro automático; q ou Esc sai.
Nenhuma imagem é gravada nem enviada: tudo fica em memória (PRIV-001).
A lógica (pose -> humor) está em control.py; aqui só se junta câmera,
MediaPipe, janela e moodulator.
"""

from __future__ import annotations

import argparse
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
    POSE_NAMES,
    palm_center,
    pose_estimate,
    pose_legend,
    toggle_compression,
)

HERE = Path(__file__).resolve().parent
MODEL = HERE / "models" / "gesture_recognizer.task"
WINDOW = "moodulator - hand mood"
MAX_VOLUME = 0.8  # AUD-001: teto conservador; a visão nunca mexe no volume
RESONANCE = 1.0  # AUD-006 (006): realce moderado e fixo na demo


def log(msg: str) -> None:
    print(f"[demo] {msg}", file=sys.stderr, flush=True)


def parse_args(argv=None):
    p = argparse.ArgumentParser(description="A pose da mão escolhe o humor da música.")
    p.add_argument("--music", required=True, help="arquivo de música (toca em loop)")
    src = p.add_mutually_exclusive_group()
    src.add_argument("--camera", type=int, default=0, help="índice da webcam (padrão 0)")
    src.add_argument("--video", help="arquivo de vídeo no lugar da câmera")
    p.add_argument("--loop-video", action="store_true", help="recomeça o vídeo no fim")
    p.add_argument("--timing", action="store_true", help="mede as etapas e mostra resumo")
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


def create_recognizer():
    opts = vision.GestureRecognizerOptions(
        base_options=BaseOptions(model_asset_path=str(MODEL)),
        running_mode=vision.RunningMode.VIDEO,
        num_hands=1,  # uma mão só (D-50)
        min_hand_detection_confidence=0.5,
        min_hand_presence_confidence=0.5,
        min_tracking_confidence=0.5,
    )
    return vision.GestureRecognizer.create_from_options(opts)


class Timing:
    """Tempos por etapa (só números, sem imagem)."""

    STAGES = ("read", "detect", "send", "total")

    def __init__(self):
        self.ms = {s: [] for s in self.STAGES}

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


def send(mood, estimate, compression):
    """Pose (estimativa ou None) + tecla c -> máquina de humor -> player.

    Devolve a troca de humor deste quadro, se houve (MoodChange ou None).
    """
    if estimate is not None:
        mood.observe(*estimate)
    mood.adjust("compression", compression)
    return mood.update()


def draw_hud(frame, *, mirror, source_label, center, pose, status, mood_status, notice):
    """Janela enxuta: indicador da câmera, a mão e um painel curto."""
    h_img, w_img = frame.shape[:2]
    green, red, white, yellow = (80, 200, 80), (40, 40, 230), (255, 255, 255), (0, 210, 255)
    grey = (170, 170, 170)

    # Indicador de captura sempre visível (PRIV-002).
    cv2.circle(frame, (w_img - 150, 28), 9, red, -1)
    cv2.putText(frame, source_label, (w_img - 135, 35), cv2.FONT_HERSHEY_SIMPLEX, 0.7, red, 2)

    if center is not None:
        x, y = center
        if mirror:
            x = 1.0 - x
        cv2.circle(frame, (int(x * w_img), int(y * h_img)), 14, green, 3)

    if center is None:
        pose_line = ("NO HAND", yellow)
    elif pose is None:
        pose_line = ("pose: -", white)
    else:
        name, score = pose
        pose_line = (f"pose: {POSE_NAMES.get(name, name)} {score:.2f}", white)

    mood = f"mood {mood_status.state}" + (" (manual)" if mood_status.manual else "")
    if mood_status.transition < 1.0:
        mood += f"  {mood_status.transition * 100:.0f}%"
    sound = f"speed {status.speed_target:.2f}x"
    if status.compression_target > 0:
        sound += "  comp"

    lines = [
        pose_line,
        (mood, white),
        (sound, white),
        (pose_legend(), grey),
        ("space pause  c comp  1/2/3 mood  0 auto  q quit", grey),
    ]
    if notice:
        lines.insert(0, (notice, yellow))
    cv2.rectangle(frame, (8, 8), (470, 18 + 26 * len(lines)), (0, 0, 0), -1)
    for i, (text, color) in enumerate(lines):
        scale = 0.45 if color == grey else 0.6
        cv2.putText(frame, text, (16, 32 + 26 * i), cv2.FONT_HERSHEY_SIMPLEX, scale, color, 1)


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
        recognizer = create_recognizer()
    except (OSError, RuntimeError, ValueError) as e:
        cap.release()
        log(f"não consegui iniciar o reconhecedor de gestos: {e}")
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
        recognizer.close()
        log(f"não consegui abrir a música: {e}")
        return 2

    timing = Timing() if args.timing else None
    # Máquina de estados (010): a pose dá as estimativas; a máquina decide.
    mood = MoodMachine(
        player, [MoodState(name, **values) for name, values in MOOD_STATES.items()], MOOD_NEUTRAL
    )
    compression = 0.0  # ajuste da tecla c (0 ou 0,7)
    is_video = args.video is not None
    mirror = not is_video  # câmera espelhada só na exibição (como um espelho)
    source_label = "VIDEO" if is_video else "CAMERA ON"

    frame_idx = 0  # vídeo: tempo = quadro / fps (repetível)
    video_offset = 0.0  # vídeo em loop: o tempo continua crescendo
    wall0 = time.monotonic()
    last_ms = -1
    camera_failed = False
    device_lost = False

    def report(change):
        if change is not None:
            log(f"humor: {change.previous} -> {change.current} ({change.reason.name.lower()})")

    player.play()
    log("rodando; " + pose_legend() + "; espaço pausa, q sai")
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
                # Câmera travou/sumiu: sem estimativas, a máquina volta ao neutro.
                if not camera_failed:
                    log("câmera parou de entregar quadros; voltando ao neutro")
                    camera_failed = True
                if not device_lost:
                    report(send(mood, None, compression))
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

            f0 = time.perf_counter()
            # O MediaPipe exige timestamps estritamente crescentes.
            ts_ms = max(int(t * 1000), last_ms + 1)
            last_ms = ts_ms

            d0 = time.perf_counter()
            rgb = cv2.cvtColor(frame, cv2.COLOR_BGR2RGB)
            result = recognizer.recognize_for_video(
                mp.Image(image_format=mp.ImageFormat.SRGB, data=rgb), ts_ms
            )
            d1 = time.perf_counter()

            center = pose = None
            if result.hand_landmarks:
                center = palm_center(result.hand_landmarks[0])
            if result.gestures and result.gestures[0]:
                top = result.gestures[0][0]
                pose = (top.category_name, top.score)

            status = player.status()
            if status.state == moodulator.PlaybackState.DeviceLost:
                if not device_lost:
                    log("dispositivo de áudio perdido; parei de enviar comandos")
                device_lost = True
            if not device_lost:
                estimate = pose_estimate(*pose) if pose else None
                report(send(mood, estimate, compression))
            s1 = time.perf_counter()

            if timing:
                timing.add("read", r1 - r0)
                timing.add("detect", d1 - d0)
                timing.add("send", s1 - d1)
                timing.add("total", s1 - f0)

            view = cv2.flip(frame, 1) if mirror else frame
            draw_hud(
                view,
                mirror=mirror,
                source_label=source_label,
                center=center,
                pose=pose,
                status=status,
                mood_status=mood.status(),
                notice="DEVICE LOST" if device_lost else None,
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
                # Tecla c (009): alterna a compressão 0 <-> 0,7 (ajuste sobre o humor).
                compression = toggle_compression(compression)
            if not device_lost and chr(key) in MOOD_KEYS:
                # Teclas 1/2/3 (010): força um humor (modo manual; poses ignoradas).
                mood.go(MOOD_KEYS[chr(key)])
                log(f"humor: {mood.state} (manual)")
            if not device_lost and chr(key) == MOOD_AUTO_KEY:
                mood.go(MOOD_NEUTRAL)
                mood.release()
                log("humor: neutro (automático, poses de novo)")
            if cv2.getWindowProperty(WINDOW, cv2.WND_PROP_VISIBLE) < 1:
                break
    except KeyboardInterrupt:
        log("Ctrl+C")
    finally:
        player.stop()
        cap.release()
        recognizer.close()
        cv2.destroyAllWindows()
        cv2.waitKey(1)

    if timing:
        timing.report()
    return 0


def main(argv=None) -> int:
    return run(parse_args(argv))


if __name__ == "__main__":
    sys.exit(main())
