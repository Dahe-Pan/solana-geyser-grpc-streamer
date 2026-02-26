import logging
import time
from concurrent import futures

import grpc

import geyser_pb2
import geyser_pb2_grpc


class GeyserStreamerServicer(geyser_pb2_grpc.GeyserStreamerServicer):
    def __init__(self) -> None:
        self._count = 0
        self._last_log = time.time()

    def SendAccountUpdate(self, request, context):  # noqa: N802 (gRPC method name)
        self._count += 1
        now = time.time()
        if now - self._last_log >= 2:
            logging.info(
                "received_updates=%s last_slot=%s last_lamports=%s",
                self._count,
                request.slot,
                request.lamports,
            )
            self._last_log = now
        return geyser_pb2.EmptyResponse()


def serve() -> None:
    logging.basicConfig(level=logging.INFO, format="%(asctime)s %(levelname)s %(message)s")
    server = grpc.server(futures.ThreadPoolExecutor(max_workers=8))
    geyser_pb2_grpc.add_GeyserStreamerServicer_to_server(GeyserStreamerServicer(), server)
    server.add_insecure_port("[::]:50051")
    server.start()
    logging.info("mock gRPC receiver listening on 0.0.0.0:50051")
    server.wait_for_termination()


if __name__ == "__main__":
    serve()
