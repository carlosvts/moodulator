# Stubs do módulo nativo moodulator._core (escritos à mão), reexportado por
# moodulator/__init__.py. Fonte: specs/004-python-binding/contracts/python-api.md
# e specs/010-mood-state-machine/contracts/api.md. Manter em sincronia com
# moodulator-py/src/lib.rs (tests/test_api.py confere os nomes).

from typing import Final, Optional, final

SPEED_MIN: Final[float]
"""Faixa de set_speed: 0.25..4.0."""
SPEED_MAX: Final[float]
TONE_MIN: Final[float]
"""Faixa de set_tone: -1.0..1.0."""
TONE_MAX: Final[float]
RESONANCE_MIN: Final[float]
"""Faixa de set_resonance: 0.7071..4.0."""
RESONANCE_MAX: Final[float]
PITCH_MIN: Final[float]
"""Faixa de set_pitch: 0.5..2.0."""
PITCH_MAX: Final[float]
REVERB_MIN: Final[float]
"""Faixa de set_reverb: 0.0..1.0."""
REVERB_MAX: Final[float]
COMPRESSION_MIN: Final[float]
"""Faixa de set_compression: 0.0..1.0."""
COMPRESSION_MAX: Final[float]

@final
class PlaybackState:
    """Estado da reprodução. Compare com ==."""

    Playing: PlaybackState
    Paused: PlaybackState
    Stopped: PlaybackState
    """Parado por stop(). Terminal."""
    Finished: PlaybackState
    """Chegou ao fim sem loop. Terminal."""
    DeviceLost: PlaybackState
    """O dispositivo de áudio parou ou sumiu. Terminal."""

    def is_terminal(self) -> bool:
        """Stopped, Finished e DeviceLost são terminais: comandos são ignorados."""

@final
class BpmSource:
    """De onde veio o BPM original (012). Compare com ==."""

    Given: BpmSource
    """Informado em PlayerOptions(bpm=...)."""
    Detected: BpmSource
    """Estimado ao abrir, com confiança suficiente (pode errar por metade/dobro)."""
    Unknown: BpmSource
    """Sem BPM: set_bpm levanta BpmUnknownError."""

@final
class PlayerOptions:
    """Opções de criação do player (padrões do core)."""

    max_volume: float
    """Teto de volume, 0.0..=4.0 (1.0 = nível do arquivo). Padrão 1.0."""
    bpm: Optional[float]
    """BPM original, se conhecido. None: a lib estima ao abrir (012). Padrão None."""
    looping: bool
    """Repetir ao chegar no fim. Padrão False."""
    rewind_on_end: bool
    """Ao chegar no fim sem loop, volta para Paused em 0 s. Padrão False."""
    tone: float
    """Timbre inicial, -1.0..=1.0 (0 = original). Padrão 0.0."""
    resonance: float
    """Ressonância inicial (Q), 0.707..=4.0. Padrão 0.7071 (sem realce)."""
    pitch: float
    """Tom inicial (razão de frequência), 0.5..=2.0. Padrão 1.0 (original)."""
    reverb: float
    """Reverb inicial, 0.0..=1.0. Padrão 0.0 (seco)."""
    compression: float
    """Compressão inicial, 0.0..=1.0. Padrão 0.0 (desligada)."""

    def __init__(
        self,
        *,
        max_volume: float = 1.0,
        bpm: Optional[float] = None,
        looping: bool = False,
        rewind_on_end: bool = False,
        tone: float = 0.0,
        resonance: float = 0.7071067811865476,
        pitch: float = 1.0,
        reverb: float = 0.0,
        compression: float = 0.0,
    ) -> None: ...

@final
class Status:
    """Retrato do player num instante. Campos podem divergir em até um callback."""

    @property
    def state(self) -> PlaybackState: ...
    @property
    def position(self) -> float:
        """Posição em segundos."""
    @property
    def duration(self) -> float:
        """Duração em segundos."""
    @property
    def speed_target(self) -> float: ...
    @property
    def speed(self) -> float:
        """Velocidade efetiva (com rampa)."""
    @property
    def volume_target(self) -> float: ...
    @property
    def volume(self) -> float:
        """Volume efetivo (com rampa)."""
    @property
    def max_volume(self) -> float: ...
    @property
    def bpm(self) -> Optional[float]:
        """BPM original × velocidade, se conhecido (informado ou detectado)."""
    @property
    def bpm_source(self) -> BpmSource:
        """De onde veio o BPM original."""
    @property
    def bpm_confidence(self) -> Optional[float]:
        """Confiança da estimativa, 0..1; None quando o BPM foi informado."""
    @property
    def stream_errors(self) -> int: ...
    @property
    def buffer_frames(self) -> int: ...
    @property
    def latency_ms(self) -> Optional[float]: ...
    @property
    def speed_clamps(self) -> int: ...
    @property
    def volume_clamps(self) -> int: ...
    @property
    def seek_clamps(self) -> int: ...
    @property
    def tone_target(self) -> float: ...
    @property
    def tone(self) -> float:
        """Timbre efetivo (com rampa)."""
    @property
    def resonance(self) -> float: ...
    @property
    def tone_clamps(self) -> int: ...
    @property
    def resonance_clamps(self) -> int: ...
    @property
    def pitch_target(self) -> float: ...
    @property
    def pitch(self) -> float:
        """Tom efetivo (com rampa e com a regra de conflito: a velocidade vence)."""
    @property
    def pitch_clamps(self) -> int: ...
    @property
    def reverb_target(self) -> float: ...
    @property
    def reverb(self) -> float:
        """Reverb efetivo (com rampa)."""
    @property
    def reverb_clamps(self) -> int: ...
    @property
    def compression_target(self) -> float: ...
    @property
    def compression(self) -> float:
        """Compressão efetiva (com rampa)."""
    @property
    def compression_clamps(self) -> int: ...
    @property
    def compression_reduction_db(self) -> float:
        """Quanto a compressão está reduzindo agora, em dB (>= 0)."""
    @property
    def limiter_reduction_db(self) -> float:
        """Quanto o limitador está reduzindo agora, em dB (>= 0); > 0 = volume alto demais."""

@final
class Player:
    """Uma música aberta e seu controle. Crie com Player.open ou Player.open_with."""

    @staticmethod
    def open(path: str) -> Player:
        """Abre com as opções padrão. Estado inicial: Paused em 0 s.

        Raises: FileError, FormatError, DeviceError.
        """
    @staticmethod
    def open_with(path: str, options: PlayerOptions) -> Player:
        """Abre com as opções dadas. Ainda não toca: chame play().

        Raises: InvalidOptionError, FileError, FormatError, DeviceError.
        """
    def play(self) -> None:
        """Começa ou retoma a reprodução."""
    def pause(self) -> None:
        """Pausa (fade de 10 ms); a posição congela."""
    def stop(self) -> None:
        """Para de vez e libera o dispositivo. Terminal."""
    def wait(self, timeout: Optional[float] = None) -> bool:
        """Espera terminar (Stopped/Finished/DeviceLost). True se terminou.

        timeout em s; None = sem limite; <= 0 = só consulta; NaN/inf = ValueError.
        Ctrl+C interrompe (KeyboardInterrupt); o player continua.
        """
    def set_speed(self, speed: float) -> None:
        """Velocidade (1.0 = original), 0.25..=4.0. Fora da faixa: limita e avisa."""
    def set_bpm(self, bpm: float) -> None:
        """Velocidade = bpm / BPM original (informado ou detectado).

        Raises BpmUnknownError quando o BPM não foi informado nem detectado com confiança.
        """
    def set_volume(self, volume: float) -> None:
        """Volume, 0.0..=max_volume, rampa de ~200 ms."""
    def set_tone(self, tone: float) -> None:
        """Timbre, -1.0..=1.0, rampa de ~200 ms. 0 = original; < 0 abafado; > 0 brilhante."""
    def set_resonance(self, q: float) -> None:
        """Ressonância (Q), 0.707..=4.0. O nível nunca passa do teto de volume."""
    def set_pitch(self, ratio: float) -> None:
        """Tom (razão de frequência), 0.5..=2.0, rampa de ~200 ms, sem mudar a velocidade.

        1.0 = original; 2.0 = uma oitava acima; semitons: 2 ** (st / 12).
        Se velocidade / tom sair de 0.25..=4.0, a velocidade vence (status().pitch).
        """
    def set_reverb(self, amount: float) -> None:
        """Reverb, 0.0..=1.0 (0 = seco; 1 = sala grande), rampa de ~200 ms.

        Pausa congela a cauda; seek a apaga; no fim da música ela soa até sumir
        antes de Finished (wait() pode demorar alguns segundos a mais).
        """
    def set_compression(self, amount: float) -> None:
        """Compressão, 0.0..=1.0 (0 = desligada; 1 = bem comprimida), rampa de ~200 ms.

        Atua antes do volume. O limitador de pico é sempre ligado (teto
        min(1, max_volume), 2 ms de atraso); veja status().limiter_reduction_db.
        """
    def set_looping(self, looping: bool) -> None:
        """Liga ou desliga o loop."""
    def seek(self, seconds: float) -> None:
        """Pula para a posição em segundos (limitada a 0..=duração)."""
    def status(self) -> Status:
        """Retrato atual."""

class MoodulatorError(Exception):
    """Base de todos os erros do moodulator."""

class FileError(MoodulatorError):
    """O arquivo não existe ou não pôde ser aberto."""

class FormatError(MoodulatorError):
    """Formato não suportado, sem faixa de áudio ou falha ao decodificar."""

class DeviceError(MoodulatorError):
    """Sem saída de áudio, configuração não suportada ou falha no stream."""

class BpmUnknownError(MoodulatorError):
    """set_bpm sem BPM original: não informado e não detectado com confiança."""

class InvalidOptionError(MoodulatorError):
    """Opção inválida em PlayerOptions."""
