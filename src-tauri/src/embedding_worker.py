"""Local EmbeddingGemma 2 inference. Standard output is the JSON-lines protocol.

Before {"ready": true} the worker reports what it is doing, so the app can show
it: {"stage": "...", "progress": 0.42 or null}. Libraries print to stderr only.
"""

import json
import os
import sys
import threading
from contextlib import redirect_stdout

REPO = "google/embeddinggemma-2"
REVISION = "f9972ac22e696a105c482202646979e33e4b5a1e"
OUT = sys.stdout


def reply(value):
    OUT.write(json.dumps(value, allow_nan=False) + "\n")
    OUT.flush()


def stage(message, progress=None):
    reply({"stage": message, "progress": progress})


def folder_bytes(folder):
    """Bytes on disk under the model's cache folder, counting each file once."""
    total = 0
    for root, _, files in os.walk(folder):
        for name in files:
            path = os.path.join(root, name)
            try:
                if not os.path.islink(path):
                    total += os.path.getsize(path)
            except OSError:
                pass
    return total


def ensure_downloaded():
    """Return True when the weights were already cached, downloading them otherwise."""
    from huggingface_hub import constants, try_to_load_from_cache

    if isinstance(try_to_load_from_cache(REPO, "model.safetensors", revision=REVISION), str):
        return True

    from huggingface_hub import HfApi, snapshot_download

    stage("Downloading the AI model")
    try:
        info = HfApi().model_info(REPO, revision=REVISION, files_metadata=True)
        expected = sum(sibling.size or 0 for sibling in info.siblings or [])
    except Exception:
        expected = 0
    folder = os.path.join(constants.HF_HUB_CACHE, "models--" + REPO.replace("/", "--"))
    start = folder_bytes(folder) if os.path.isdir(folder) else 0
    finished = threading.Event()
    failure = []

    def download():
        try:
            snapshot_download(REPO, revision=REVISION)
        except Exception as error:  # reported below
            failure.append(error)
        finally:
            finished.set()

    threading.Thread(target=download, daemon=True).start()
    reported = None
    while not finished.wait(0.5):
        if expected:
            done = max(0, folder_bytes(folder) - start)
            progress = round(min(done / expected, 0.99), 3)
            if progress != reported:
                reported = progress
                stage("Downloading the AI model", progress)
    if failure:
        raise RuntimeError(
            f"Could not download EmbeddingGemma 2. Check your internet connection. ({failure[0]})"
        )
    return False


def video_input(path):
    import av
    import numpy as np

    # Some containers omit the frame count. Count those once before sampling
    # so the end of the clip is represented too.
    with av.open(path) as container:
        stream = container.streams.video[0]
        total = stream.frames or sum(1 for _ in container.decode(video=0))
        fps = float(stream.average_rate or 1)
    if total == 0:
        raise ValueError("Video contains no frames")
    duration = total / fps
    count = min(8, total, max(1, round(duration)))
    indices = set(np.linspace(0, total - 1, count, dtype=int))
    frames = []
    with av.open(path) as container:
        for index, frame in enumerate(container.decode(video=0)):
            if index in indices:
                image = frame.to_image()
                image.thumbnail((512, 512))
                frames.append(np.asarray(image))
                if len(frames) == count:
                    break
    return {"video": {"array": np.stack(frames), "video_metadata": {
        "fps": len(frames) / duration, "duration": duration, "total_num_frames": len(frames)
    }}}


def load():
    stage("Loading AI libraries")
    try:
        import huggingface_hub  # noqa: F401
        import torch
        from sentence_transformers import SentenceTransformer
    except ImportError as error:
        reply({"error": f"The AI libraries are not installed ({error.name or error}).", "code": "setup"})
        return None

    cached = ensure_downloaded()
    stage("Loading the AI model")
    torch.set_num_threads(min(4, torch.get_num_threads()))
    dtype = torch.bfloat16 if torch.cuda.is_available() and torch.cuda.is_bf16_supported() else torch.float32
    # A cached model loads without asking the Hub for updates: faster, and it works offline.
    model = SentenceTransformer(REPO, revision=REVISION, model_kwargs={"dtype": dtype}, local_files_only=cached)
    stage("Warming up")
    # The first encode allocates buffers. Doing it now keeps the user's first search fast.
    model.encode("warm up", prompt_name="SearchQuery", normalize_embeddings=True, truncate_dim=256, show_progress_bar=False)
    return model


def main():
    try:
        with redirect_stdout(sys.stderr):
            model = load()
    except Exception as error:
        reply({"error": f"Could not load EmbeddingGemma 2: {error}"})
        return
    if model is None:
        return
    reply({"ready": True})
    for line in sys.stdin:
        try:
            request = json.loads(line)
            kind = request["kind"]
            value = request["value"]
            prompt = None
            processing = {}
            if kind == "query":
                prompt = "SearchQuery"
            elif kind == "text":
                value = f"title: {request['title']} | text: {value}"
            elif kind == "video":
                value = video_input(value)
                processing = {"video": {"do_sample_frames": False}}
            else:
                value = {kind: value}
            with redirect_stdout(sys.stderr):
                vector = model.encode(
                    value, prompt_name=prompt, normalize_embeddings=True,
                    truncate_dim=256, show_progress_bar=False, processing_kwargs=processing,
                )
            reply({"vector": vector.tolist()})
        except Exception as error:
            reply({"error": str(error)})


if __name__ == "__main__":
    main()
