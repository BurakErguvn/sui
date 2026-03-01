# Sui Private Chain — Yerel Kubernetes Ortamı

4 validator içeren bir Sui private chain'i `kind` üzerinde çalıştırma ve izleme rehberi.

---

## Önkoşullar

| Araç | Kurulum |
|------|---------|
| Docker | `sudo usermod -aG docker $USER` (grup ekle, yeniden giriş yap) |
| kind | `curl -Lo /usr/local/bin/kind https://kind.sigs.k8s.io/dl/v0.26.0/kind-linux-amd64 && chmod +x /usr/local/bin/kind` |
| kubectl | `sudo apt-get install -y kubectl` |
| python3 | Genellikle yüklü gelir |

---

## İlk Kurulum (Bir kez yapılır)

### 1. sui CLI Build Et

```bash
cd ~/Belgeler/sui
cargo build --release -p sui
# ~20 dk sürer, docker image build cache'i varsa daha kısa
```

### 2. Docker Image Build Et

```bash
docker build -t sui-node:local -f docker/sui-node/Dockerfile .
# ~15-20 dk sürer
```

### 3. kind Cluster Oluştur

```bash
kind create cluster --config k8s/kind-config.yaml --name sui-local
kind load docker-image sui-node:local --name sui-local
```

### 4. Genesis Üret

```bash
chmod +x k8s/sui-local/generate-genesis.sh
k8s/sui-local/generate-genesis.sh
# → k8s/sui-local/01-genesis-configmap.yaml
# → k8s/sui-local/02-validator-configs-secret.yaml oluşturulur
```

### 5. K8s Kaynaklarını Deploy Et

```bash
cd ~/Belgeler/sui

# Büyük genesis ConfigMap için create kullan (apply'ın 262KB limiti var)
kubectl create -f k8s/sui-local/01-genesis-configmap.yaml

# Geri kalanları apply ile uygula
kubectl apply -f k8s/sui-local/
```

---

## Günlük Kullanım

### Başlatma

kind cluster zaten oluşturulmuşsa sadece Kubernetes kaynakları var olduğu sürece podlar otomatik çalışır. Bilgisayarı yeniden başlattıktan sonra:

```bash
# kind cluster'ı yeniden başlat (cluster silinmeden durumu korunur)
docker start sui-local-control-plane

# Podların durumunu kontrol et
kubectl get pods -n sui-private
```

Podlar `Running` durumuna gelene kadar ~30-60 saniye bekleyin.

### Durdurma (veriler korunur)

```bash
# kind cluster'ı durdur — pod'lar, DB ve K8s state olduğu gibi kalır
docker stop sui-local-control-plane

# Yeniden başlatmak için:
docker start sui-local-control-plane
kubectl get pods -n sui-private -w   # Running olana kadar bekle
```

### Sıfırlama (DB temizlenir, aynı genesis ile yeniden başlar)

Validator pod'larını silmek yeterli — `emptyDir` pod ile birlikte silinir.
Genesis, config ve K8s kaynakları değişmez.

```bash
kubectl delete pods -n sui-private -l app=sui-validator --force --grace-period=0
# StatefulSet otomatik yeni pod'lar oluşturur, epoch 0'dan başlar
kubectl get pods -n sui-private -w
```

### Tamamen Silme (genesis dahil her şey silinir)

```bash
kind delete cluster --name sui-local
```

Tekrar başlatmak için **İlk Kurulum** adımlarının tamamını uygulayın (3. adımdan itibaren).

---

## İzleme

### Grafana — `http://localhost:3000`

- **Kullanıcı:** admin
- **Şifre:** sui-private
- **Dashboard:** Dashboards → Sui Private Chain → "Sui Private Chain - Node Monitoring"

| Panel | Açıklama |
|-------|----------|
| Checkpoint İlerlemesi | 4 validator'da eş zamanlı artan checkpoint sayısı |
| Bağlı P2P Peer Sayısı | Her validator 3 peer görüyor olmalı |
| Checkpoint TPS | Saniyede işlenen checkpoint (~40 TPS beklenir) |
| Consensus Certifier GC Round | Consensus turları |
| Checkpoint Execution Latency | Ortalama execution süresi |
| Mevcut Epoch | 60 saniyede bir artar |

### Prometheus — `http://localhost:9090`

Önemli sorgular:

```promql
# Checkpoint ilerlemesi (validator bazında)
last_executed_checkpoint

# P2P bağlantı sayısı (her validator 3 görmeli)
sui_quinn_network_peers

# Anlık TPS
checkpoint_exec_sync_tps

# Mevcut epoch
current_epoch

# Consensus round
consensus_certifier_gc_round
```

### Canlı Log İzleme

```bash
# Checkpoint ve konsensus logları
kubectl logs -n sui-private validator-0 -f | grep -E "checkpoint|round|peer|commit|epoch"

# Tüm validatörleri paralel izle (tmux/birden fazla terminal)
kubectl logs -n sui-private validator-1 -f | grep -E "checkpoint|peer"
kubectl logs -n sui-private validator-2 -f | grep -E "checkpoint|peer"
kubectl logs -n sui-private validator-3 -f | grep -E "checkpoint|peer"

# Ham metrik çekme (port-forward ile)
kubectl port-forward -n sui-private validator-0 9184:9184 &
curl http://localhost:9184/metrics | grep -E "last_executed|current_epoch|network_peers"
```

---

## Sorun Giderme

### Pod'lar `CrashLoopBackOff` durumunda

```bash
# Hata mesajını incele
kubectl logs -n sui-private validator-0 --previous | tail -30
kubectl describe pod -n sui-private validator-0 | grep -A 15 Events
```

**genesis ConfigMap eksik:**
```bash
kubectl create -f k8s/sui-local/01-genesis-configmap.yaml
kubectl delete pods -n sui-private -l app=sui-validator --force --grace-period=0
```

**Protocol version uyumsuzluğu** (assertion failed: cancel_for_failed_dkg_early):
Genesis eski `sui` binary'si ile oluşturulmuş. Yeniden üretin:
```bash
k8s/sui-local/generate-genesis.sh
kubectl delete configmap sui-genesis -n sui-private
kubectl delete secret sui-validator-configs -n sui-private
kubectl create -f k8s/sui-local/01-genesis-configmap.yaml
kubectl apply -f k8s/sui-local/02-validator-configs-secret.yaml
kubectl delete pods -n sui-private -l app=sui-validator --force --grace-period=0
```

### Grafana "No Data" gösteriyor

```bash
# Prometheus'un validatörleri scrape ettiğini doğrula
kubectl port-forward -n sui-private svc/prometheus 19090:9090 &
curl -s http://localhost:19090/api/v1/targets | python3 -c "
import sys,json
d=json.load(sys.stdin)
for t in d['data']['activeTargets']:
    print(t['scrapeUrl'], t['health'])
"

# Grafana ConfigMap'ini güncelle ve pod'u yeniden başlat
kubectl apply -f k8s/sui-local/07-grafana.yaml
kubectl rollout restart deployment/grafana -n sui-private
```

### kind cluster bulunamıyor

```bash
# Cluster listesini kontrol et
kind get clusters

# Docker konteynerinin durumu
docker ps -a | grep sui-local

# Durmuşsa başlat
docker start sui-local-control-plane

# kubeconfig'i yeniden yükle
kind export kubeconfig --name sui-local
```

---

## Mimari Özeti

```
kind cluster (sui-local)
└── namespace: sui-private
    ├── validator-0  (StatefulSet pod) ─┐
    ├── validator-1  (StatefulSet pod)  ├── P2P: UDP 8084 (Anemo/QUIC)
    ├── validator-2  (StatefulSet pod)  ├── Consensus: TCP 8083 (Mysticeti)
    ├── validator-3  (StatefulSet pod) ─┘  Metrics: TCP 9184
    ├── prometheus   (Deployment)      ── Metrik toplar → localhost:9090
    └── grafana      (Deployment)      ── Dashboard   → localhost:3000
```

**Node İletişim Portları:**

| Port | Protokol | Kullanım |
|------|----------|----------|
| 8080 | TCP | Transaction/Protocol (gRPC) |
| 8083 | TCP | Mysticeti consensus |
| 8084 | UDP | P2P state sync (Anemo/QUIC) |
| 8081 | UDP | Narwhal primary (legacy) |
| 8082 | UDP | Narwhal worker (legacy) |
| 9184 | TCP | Prometheus metrikleri |
| 9000 | TCP | JSON-RPC (validator-0 → host:9000) |

**Validator DNS Adresleri (cluster içi):**
- `validator-0.sui-validators.sui-private.svc.cluster.local`
- `validator-1.sui-validators.sui-private.svc.cluster.local`
- `validator-2.sui-validators.sui-private.svc.cluster.local`
- `validator-3.sui-validators.sui-private.svc.cluster.local`
