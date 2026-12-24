FROM mcr.microsoft.com/devcontainers/base:ubuntu24.04

RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        build-essential \
        curl \
        pkg-config \
        libasound2-dev \
        libayatana-appindicator3-dev \
        libwebkit2gtk-4.1-dev \
        tzdata \
    && rm -rf /var/lib/apt/lists/* \
    && rm -f /etc/sudoers.d/vscode

RUN mkdir -p /home/vscode/breaksmith/node_modules \
    && chown -R vscode:vscode /home/vscode/breaksmith
