# crypto-perf-test

Compare raw performance of various crypto algorithms / operations:

- of different algorithms of the same type
    - KEMs (encap, decap)
        - X25519
        - X448
        - P-256
        - P-384
        - P-521
        - ML-KEM-768
        - ML-KEM-1024
        - MLKEM768-P256 [1]
        - MLKEM768-X25519 [1]
        - MLKEM1024-P384 [1]
    - Signature Algorithms (sign, verify, batch verify)
        - Ed25519
        - Ed448
        - P-256
        - P-384
        - P-521
        - ML-DSA-44
        - ML-DSA-65
        - ML-DSA-87
    - AEAD Algorithms (encrypt, decrypt)
        - AES-128-GCM
        - AES-256-GCM
        - ChaCha20-Poly1305
        - Aegis
    - Hash functions
        - SHA-256
        - SHA-384
        - SHA-512
        - SHA3-256
        - SHA3-384
        - SHA3-512
    - KDF
        - HKDF-SHA256
        - HKDF-SHA384
        - SHAKE128
        - SHAKE256
- with different implementations
    - Rust Crypto
    - aws-lc-rs
    - OpenSSL v3.5.10
    - OpenSSL v4.1.1
- under different target architectures
    - amd64
    - aarch64
    - wasm32

[1] https://www.ietf.org/archive/id/draft-irtf-cfrg-concrete-hybrid-kems-04.html
