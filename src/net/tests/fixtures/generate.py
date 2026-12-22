"""Generate disposable .invalid TLS fixtures once with Python cryptography."""
from datetime import datetime
from pathlib import Path
from cryptography import x509 as x
from cryptography.hazmat.primitives import serialization as s, hashes
from cryptography.hazmat.primitives.asymmetric import ec

def key():
    return ec.generate_private_key(ec.SECP256R1())

def name(n):
    return x.Name([x.NameAttribute(x.NameOID.COMMON_NAME, n)])

def issue(label, subject, issuer, public, signer, start=2020, end=2040):
    ca = label == 'ca'
    cert = (x.CertificateBuilder().issuer_name(name(issuer)).subject_name(name(subject))
            .serial_number(x.random_serial_number()).public_key(public.public_key())
            .not_valid_before(datetime(start, 1, 1)).not_valid_after(datetime(end, 1, 1))
            .add_extension(x.BasicConstraints(ca, None), True))
    if not ca:
        cert = cert.add_extension(x.SubjectAlternativeName([x.DNSName(subject)]), False)
    Path(label + '.der').write_bytes(cert.sign(signer, hashes.SHA256()).public_bytes(s.Encoding.DER))

ca, leaf = key(), key()
host = 'pin.invalid'
issue('ca', 'Test CA', 'Test CA', ca, ca)
issue('ok', host, 'Test CA', leaf, ca)
issue('past', host, 'Test CA', leaf, ca, 2019, 2021)
issue('future', host, 'Test CA', leaf, ca, 2035, 2040)
issue('self', host, host, leaf, leaf)
issue('other', host, 'Other CA', leaf, key())
Path('key.der').write_bytes(leaf.private_bytes(s.Encoding.DER, s.PrivateFormat.PKCS8, s.NoEncryption()))
