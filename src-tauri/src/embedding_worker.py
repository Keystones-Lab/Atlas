"""Local EmbeddingGemma 2 inference. Standard output is the JSON-lines protocol."""

import json
import sys
from contextlib import redirect_stdout


def reply(value):
    print(json.dumps(value, allow_nan=False), flush=True)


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


def main():
    try:
        with redirect_stdout(sys.stderr):
            import torch
            from sentence_transformers import SentenceTransformer

            torch.set_num_threads(min(4, torch.get_num_threads()))
            dtype = torch.bfloat16 if torch.cuda.is_bf16_supported() else torch.float32
            model = SentenceTransformer(
                "google/embeddinggemma-2",
                revision="f9972ac22e696a105c482202646979e33e4b5a1e",
                model_kwargs={"dtype": dtype},
            )
    except Exception as error:
        reply({"error": f"Could not load EmbeddingGemma 2: {error}"})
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
