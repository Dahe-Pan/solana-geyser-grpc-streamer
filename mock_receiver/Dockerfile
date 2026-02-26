FROM python:3.12-slim

WORKDIR /app

COPY mock_receiver/requirements.txt /app/requirements.txt
RUN pip install --no-cache-dir -r /app/requirements.txt

COPY proto /proto
RUN python -m grpc_tools.protoc -I/proto --python_out=/app --grpc_python_out=/app /proto/geyser.proto

COPY mock_receiver/server.py /app/server.py

EXPOSE 50051
CMD ["python", "/app/server.py"]
