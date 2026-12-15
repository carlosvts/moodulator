"""US3: wait(timeout) sem prender o programa (SC-003, FR-006)."""

import os
import signal
import threading
import time

import pytest


def test_wait_timeout_while_playing(player):
    player.play()
    t = time.perf_counter()
    assert player.wait(1.0) is False
    elapsed = time.perf_counter() - t
    assert abs(elapsed - 1.0) <= 0.05, elapsed


def test_wait_after_stop_is_fast(player):
    player.play()
    player.stop()
    t = time.perf_counter()
    assert player.wait(1.0) is True
    assert time.perf_counter() - t <= 0.3  # inclui o fade e o fechamento do stream


def test_wait_without_limit_after_stop(player):
    player.stop()
    assert player.wait() is True


@pytest.mark.parametrize("timeout", [0, 0.0, -1])
def test_wait_zero_or_negative_only_checks(player, timeout):
    t = time.perf_counter()
    assert player.wait(timeout) is False
    assert time.perf_counter() - t <= 0.05


@pytest.mark.parametrize("timeout", [float("nan"), float("inf"), float("-inf")])
def test_wait_non_finite_is_value_error(player, timeout):
    with pytest.raises(ValueError):
        player.wait(timeout)


def test_ctrl_c_interrupts_wait_10x(player):
    player.play()
    for _ in range(10):
        timer = threading.Timer(0.3, os.kill, (os.getpid(), signal.SIGINT))
        t = time.perf_counter()
        timer.start()
        with pytest.raises(KeyboardInterrupt):
            player.wait()
        assert time.perf_counter() - t <= 1.0
        timer.join()
    # O player continua tocando depois do Ctrl+C.
    assert not player.status().state.is_terminal()


def test_other_threads_run_during_wait(player):
    player.play()
    count = 0
    stop = threading.Event()

    def counter():
        nonlocal count
        while not stop.is_set():
            count += 1
            time.sleep(0.01)

    th = threading.Thread(target=counter)
    th.start()
    player.wait(0.5)
    stop.set()
    th.join()
    assert count >= 20  # ~50 esperados em 0,5 s
