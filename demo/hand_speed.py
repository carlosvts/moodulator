"""Demo: a altura da mão ajusta o parâmetro que o teclado escolhe (D-51).

    v velocidade (0,5x embaixo .. 2x em cima)   p tom (-12 .. +12 semitons)
    t timbre (abafado .. brilhante)             r reverb (seco .. salão)

Ao trocar de parâmetro, o anterior fica onde parou (os efeitos se somam);
x volta tudo ao original; sem mão, o escolhido volta ao original em ~2,5 s.
1/2/3 aplicam um humor (calmo, alegre, agitado) e a mão ajusta por cima;
0 volta ao neutro; c liga/desliga a compressão; espaço pausa; q sai.

    python demo/hand_speed.py --music musics/i-wish-you-love.mp3            # webcam 0
    python demo/hand_speed.py --music ... --video demo/videos/mao.mp4      # vídeo

Nenhuma imagem é gravada nem enviada: tudo fica em memória (PRIV-001).
A lógica está em control.py; aqui só se junta câmera, MediaPipe, janela e
moodulator.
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
    PARAM_KEYS,
    PARAMS,
    RESET_KEY,
    HandParams,
    palm_center,
    palm_height,
    toggle_compression,
)

HERE = Path(__file__).resolve().parent
MODEL = HERE / "models" / "hand_landmarker.task"
WINDOW = "moodulator - hand"
MAX_VOLUME = 0.8  # AUD-001: teto conservador; a visão nunca mexe no volume
RESONANCE = 1.0  # AUD-006 (006): realce moderado e fixo na demo


def log(msg: str) -> None:
    print(f"[demo] {msg}", file=sys.stderr, flush=True)


def parse_args(argv=None):
    p = argparse.ArgumentParser(description="A altura da mão ajusta o parâmetro escolhido no teclado.")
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


def create_landmarker():
    opts = vision.HandLandmarkerOptions(
        base_options=BaseOptions(model_asset_path=str(MODEL)),
        running_mode=vision.RunningMode.VIDEO,
        num_hands=1,  # uma mão só (D-50)
        min_hand_detection_confidence=0.5,
        min_hand_presence_confidence=0.5,
        min_tracking_confidence=0.5,
    )
    return vision.HandLandmarker.create_from_options(opts)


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


def send(mood, values, compression):
    """Valores da mão + tecla c -> ajustes sobre o humor -> player (010)."""
    for name, v in values.items():
        mood.adjust(name, v)
    mood.adjust("compression", compression)
    mood.update()


def draw_hud(frame, *, mirror, source_label, center, hp, status, mood_status, notice):
    """Janela: indicador da câmera, a mão, a barra do parâmetro escolhido e um
    painel com todos os parâmetros (o escolhido em destaque)."""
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

    # Barra à direita: a altura que controla o parâmetro escolhido.
    top, bottom, bx = 60, h_img - 40, w_img - 30
    cv2.rectangle(frame, (bx - 10, top), (bx + 10, bottom), white, 1)
    # Traço = altura do valor original (meio para velocidade/tom/timbre, base para reverb).
    p = PARAMS[hp.selected]
    oy = int(bottom - p.to_height(p.original) * (bottom - top))
    cv2.line(frame, (bx - 14, oy), (bx + 14, oy), grey, 1)
    level = int(bottom - hp.height * (bottom - top))
    cv2.rectangle(frame, (bx - 9, level), (bx + 9, bottom - 1), green, -1)
    label = PARAMS[hp.selected].label
    cv2.putText(frame, label, (bx - 60, bottom + 25), cv2.FONT_HERSHEY_SIMPLEX, 0.6, green, 2)

    # Painel: um parâmetro por linha ("> " = o que a mão controla agora).
    lines = []
    if notice:
        lines.append((notice, yellow, 0.6))
    if not hp.hand_visible:
        lines.append(("NO HAND", yellow, 0.6))
    for name, p in PARAMS.items():
        mark = ">" if name == hp.selected else " "
        text = f"{mark} {p.key}  {p.label:<7}{p.show(name, hp.values[name])}"
        lines.append((text, green if name == hp.selected else white, 0.6))
    mood = f"mood {mood_status.state}"
    if mood_status.transition < 1.0:
        mood += f"  {mood_status.transition * 100:.0f}%"
    if status.compression_target > 0:
        mood += "  comp"
    lines.append((mood, white, 0.6))
    lines.append(("v/p/t/r param  x reset  1/2/3 mood  0 neutral", grey, 0.45))
    lines.append(("c comp  space pause  q quit", grey, 0.45))
    cv2.rectangle(frame, (8, 8), (400, 18 + 26 * len(lines)), (0, 0, 0), -1)
    for i, (text, color, scale) in enumerate(lines):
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
    # Máquina de estados (010): o humor dá a base; a mão, o ajuste.
    mood = MoodMachine(
        player, [MoodState(name, **values) for name, values in MOOD_STATES.items()], MOOD_NEUTRAL
    )
    compression = 0.0  # ajuste da tecla c (0 ou 0,7)
    hp = HandParams()
    is_video = args.video is not None
    mirror = not is_video  # câmera espelhada só na exibição (como um espelho)
    source_label = "VIDEO" if is_video else "CAMERA ON"

    frame_idx = 0  # vídeo: tempo = quadro / fps (repetível)
    video_offset = 0.0  # vídeo em loop: o tempo continua crescendo
    wall0 = time.monotonic()
    last_ms = -1
    camera_failed = False
    device_lost = False

    player.play()
    log("rodando; v/p/t/r escolhem o parâmetro, x reseta, 1/2/3 humor, q sai")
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
                # Câmera travou/sumiu: trata como sem mão (o escolhido volta ao original).
                if not camera_failed:
                    log("câmera parou de entregar quadros; tratando como sem mão")
                    camera_failed = True
                values = hp.update(time.monotonic() - wall0, None)
                if not device_lost:
                    send(mood, values, compression)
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
            result = landmarker.detect_for_video(
                mp.Image(image_format=mp.ImageFormat.SRGB, data=rgb), ts_ms
            )
            d1 = time.perf_counter()

            center = h = None
            if result.hand_landmarks:
                center = palm_center(result.hand_landmarks[0])
                h = palm_height(result.hand_landmarks[0])
            values = hp.update(t, h)

            status = player.status()
            if status.state == moodulator.PlaybackState.DeviceLost:
                if not device_lost:
                    log("dispositivo de áudio perdido; parei de enviar comandos")
                device_lost = True
            if not device_lost:
                send(mood, values, compression)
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
                hp=hp,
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
            if chr(key) in PARAM_KEYS:
                # v/p/t/r (D-51): a mão passa a controlar outro parâmetro.
                hp.select(PARAM_KEYS[chr(key)])
                log(f"mão controla: {hp.selected}")
            if chr(key) == RESET_KEY:
                hp.reset()
                log("parâmetros de volta ao original")
            if not device_lost and chr(key) in MOOD_KEYS:
                # Teclas 1/2/3 (010): aplica um humor; a mão ajusta por cima.
                mood.go(MOOD_KEYS[chr(key)])
                log(f"humor: {mood.state}")
            if not device_lost and chr(key) == MOOD_AUTO_KEY:
                mood.go(MOOD_NEUTRAL)
                log("humor: neutro")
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
