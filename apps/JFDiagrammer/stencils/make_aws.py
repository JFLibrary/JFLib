#!/usr/bin/env python3
"""make_aws.py -- the AWS stencils of JFDiagrammer (JD32, SH-095 to SH-121, SH-G06) from the
official AWS Architecture Icons package.

    python -I apps/JFDiagrammer/stencils/make_aws.py PACKAGE

PACKAGE is the "Icon package" ZIP of https://aws.amazon.com/architecture/icons/ or the folder it
was unpacked into.  The script

  - copies the SVG files it uses byte for byte into the stencil folders (the icons stay as AWS
    made them: decision F3, CC BY-ND 2.0; only a file name with a space or "&" is spelt without),
  - writes one stencil per AWS category (stencils/aws_<key>/: stencil.txt and a .master per icon,
    services first, then resources, the category icon last) and the stencil of the group frames
    (stencils/aws_groups/: containers with the group icon at the top left),
  - writes stencils/aws_common/ (icon.inc, frame.inc, manifest.txt with the SHA-256 of every
    copied file and the package it came from).

Run it again with a new package to bring a new release in (SH-G06: "Abgleich"): it removes what it
wrote before (every file in stencils/aws_* except aws_common/README.md) and writes everything anew;
`git diff --stat` then shows what AWS changed.  Do not edit the generated files by hand.

The package is foreign data: this script only reads it (zipfile or the files), runs nothing from it
and writes only below stencils/.
"""

import hashlib
import io
import os
import re
import sys
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
COMMON = HERE / "aws_common"
LANGS = ("de", "en", "es", "it", "fr")

# ---------------------------------------------------------------- the categories

# package category (Arch_<key>, Res_<key>, Arch-Category_<key>) -> (folder, file stem, SH, names)
CATEGORIES = [
    ("General-Icons", "aws_general", "awsgen", "SH-095", ("AWS Allgemein", "AWS General", "AWS General", "AWS Generale", "AWS Général")),
    ("Analytics", "aws_analytics", "awsana", "SH-104", ("AWS Analyse", "AWS Analytics", "AWS Análisis", "AWS Analisi", "AWS Analytique")),
    ("Application-Integration", "aws_app_integration", "awsint", "SH-105", ("AWS Anwendungsintegration", "AWS Application Integration", "AWS Integración de aplicaciones", "AWS Integrazione delle applicazioni", "AWS Intégration d'applications")),
    ("Artificial-Intelligence", "aws_ai", "awsai", "SH-100", ("AWS Künstliche Intelligenz", "AWS Artificial Intelligence", "AWS Inteligencia artificial", "AWS Intelligenza artificiale", "AWS Intelligence artificielle")),
    ("Blockchain", "aws_blockchain", "awsblk", "SH-106", ("AWS Blockchain", "AWS Blockchain", "AWS Cadena de bloques", "AWS Blockchain", "AWS Chaîne de blocs")),
    ("Business-Applications", "aws_business", "awsbiz", "SH-121", ("AWS Geschäftsanwendungen", "AWS Business Applications", "AWS Aplicaciones empresariales", "AWS Applicazioni aziendali", "AWS Applications d'entreprise")),
    ("Cloud-Financial-Management", "aws_cost", "awscost", "SH-111", ("AWS Kostenmanagement", "AWS Cloud Financial Management", "AWS Gestión de costes", "AWS Gestione dei costi", "AWS Gestion des coûts")),
    ("Compute", "aws_compute", "awscomp", "SH-097", ("AWS Rechenleistung", "AWS Compute", "AWS Computación", "AWS Calcolo", "AWS Calcul")),
    ("Containers", "aws_containers", "awscont", "SH-097", ("AWS Container", "AWS Containers", "AWS Contenedores", "AWS Container", "AWS Conteneurs")),
    ("Customer-Enablement", "aws_enablement", "awsenab", "SH-112", ("AWS Kundenunterstützung", "AWS Customer Enablement", "AWS Habilitación de clientes", "AWS Supporto ai clienti", "AWS Accompagnement des clients")),
    ("Databases", "aws_databases", "awsdb", "SH-108", ("AWS Datenbanken", "AWS Databases", "AWS Bases de datos", "AWS Database", "AWS Bases de données")),
    ("Developer-Tools", "aws_devtools", "awsdev", "SH-109", ("AWS Entwicklerwerkzeuge", "AWS Developer Tools", "AWS Herramientas para desarrolladores", "AWS Strumenti per sviluppatori", "AWS Outils pour développeurs")),
    ("End-User-Computing", "aws_end_user", "awseuc", "SH-098", ("AWS Endbenutzer-Computing", "AWS End User Computing", "AWS Informática para usuarios finales", "AWS Elaborazione per utenti finali", "AWS Informatique pour utilisateurs finaux")),
    ("Front-End-Web-Mobile", "aws_frontend", "awsweb", "SH-101", ("AWS Web und Mobil", "AWS Front-End Web & Mobile", "AWS Web y móvil", "AWS Web e mobile", "AWS Web et mobile")),
    ("Games", "aws_games", "awsgame", "SH-120", ("AWS Spieletechnik", "AWS Games", "AWS Videojuegos", "AWS Videogiochi", "AWS Jeux vidéo")),
    ("Internet-of-Things", "aws_iot", "awsiot", "SH-099", ("AWS Internet der Dinge", "AWS Internet of Things", "AWS Internet de las cosas", "AWS Internet delle cose", "AWS Internet des objets")),
    ("Management-Tools", "aws_management", "awsmgmt", "SH-114", ("AWS Verwaltung und Steuerung", "AWS Management & Governance", "AWS Administración y gobernanza", "AWS Gestione e governance", "AWS Gestion et gouvernance")),
    ("Media-Services", "aws_media", "awsmedia", "SH-115", ("AWS Mediendienste", "AWS Media Services", "AWS Servicios multimedia", "AWS Servizi multimediali", "AWS Services multimédias")),
    ("Migration-Modernization", "aws_migration", "awsmig", "SH-116", ("AWS Migration und Modernisierung", "AWS Migration & Modernization", "AWS Migración y modernización", "AWS Migrazione e modernizzazione", "AWS Migration et modernisation")),
    ("Networking-Content-Delivery", "aws_networking", "awsnet", "SH-102", ("AWS Netzwerk und Auslieferung", "AWS Networking & Content Delivery", "AWS Redes y entrega de contenido", "AWS Reti e distribuzione di contenuti", "AWS Réseau et diffusion de contenu")),
    ("Quantum-Technologies", "aws_quantum", "awsqnt", "SH-103", ("AWS Quantentechnik", "AWS Quantum Technologies", "AWS Tecnologías cuánticas", "AWS Tecnologie quantistiche", "AWS Technologies quantiques")),
    ("Satellite", "aws_satellite", "awssat", "SH-118", ("AWS Satellit", "AWS Satellite", "AWS Satélite", "AWS Satellite", "AWS Satellite")),
    ("Security-Identity", "aws_security", "awssec", "SH-110", ("AWS Sicherheit und Identität", "AWS Security, Identity & Compliance", "AWS Seguridad e identidad", "AWS Sicurezza e identità", "AWS Sécurité et identité")),
    ("Storage", "aws_storage", "awsstor", "SH-119", ("AWS Speicher", "AWS Storage", "AWS Almacenamiento", "AWS Archiviazione", "AWS Stockage")),
]

# resource folders whose key differs from the service folders'
RES_KEYS = {"IoT": "Internet-of-Things", "Management-Governance": "Management-Tools"}
# category icons without a service folder: the stencil that takes them
CAT_EXTRA = {"Customer-Experience": "Business-Applications", "Multicloud-and-Hybrid": "General-Icons", "Serverless": "Compute"}

# the category names alone (the category icons' names and texts, the prompts)
def cat_names(key):
    for k, _, _, _, names in CATEGORIES:
        if k == key:
            return tuple(n[4:] if n.startswith("AWS ") else n for n in names)
    raise KeyError(key)

CAT_EXTRA_NAMES = {
    "Customer-Experience": ("Kundenerlebnis", "Customer Experience", "Experiencia del cliente", "Esperienza del cliente", "Expérience client"),
    "Multicloud-and-Hybrid": ("Multi-Cloud und Hybrid", "Multicloud and Hybrid", "Multinube e híbrida", "Multicloud e ibrido", "Multicloud et hybride"),
    "Serverless": ("Serverlos", "Serverless", "Sin servidor", "Serverless", "Sans serveur"),
}

# the services that come first (the quick shapes, SH-G04); the rest alphabetically
FIRST = {
    "Compute": ["Amazon EC2", "AWS Lambda", "Amazon EC2 Auto Scaling", "AWS Elastic Beanstalk", "Amazon Lightsail", "AWS Batch"],
    "Containers": ["Amazon Elastic Container Service", "Amazon Elastic Kubernetes Service", "AWS Fargate", "Amazon Elastic Container Registry"],
    "Storage": ["Amazon Simple Storage Service", "Amazon Elastic Block Store", "Amazon EFS", "Amazon Simple Storage Service Glacier", "AWS Backup", "Amazon FSx"],
    "Databases": ["Amazon RDS", "Amazon Aurora", "Amazon DynamoDB", "Amazon ElastiCache", "Amazon DocumentDB", "Amazon Neptune"],
    "Networking-Content-Delivery": ["Amazon Virtual Private Cloud", "Elastic Load Balancing", "Amazon CloudFront", "Amazon Route 53", "Amazon API Gateway", "AWS Direct Connect"],
    "Application-Integration": ["Amazon Simple Queue Service", "Amazon Simple Notification Service", "Amazon EventBridge", "AWS Step Functions", "Amazon MQ"],
    "Security-Identity": ["AWS Identity and Access Management", "AWS Key Management Service", "AWS WAF", "AWS Shield", "Amazon Cognito", "AWS Secrets Manager"],
    "Management-Tools": ["Amazon CloudWatch", "AWS CloudFormation", "AWS CloudTrail", "AWS Systems Manager", "AWS Config", "AWS Organizations"],
    "Analytics": ["Amazon Athena", "Amazon Redshift", "Amazon Kinesis", "AWS Glue", "Amazon EMR", "Amazon OpenSearch Service"],
    "Artificial-Intelligence": ["Amazon Bedrock", "Amazon SageMaker AI", "Amazon Q", "Amazon Rekognition", "Amazon Comprehend", "Amazon Textract"],
    "Developer-Tools": ["AWS CodePipeline", "AWS CodeBuild", "AWS CodeDeploy", "AWS Cloud Development Kit", "AWS Command Line Interface", "AWS X-Ray"],
    "Internet-of-Things": ["AWS IoT Core", "AWS IoT Greengrass", "AWS IoT SiteWise", "AWS IoT Device Management"],
}

# names AWS spells otherwise than the file name says
FIX = {
    "AWS rePost": "AWS re:Post",
    "AWS rePost Private": "AWS re:Post Private",
    "AWS X Ray": "AWS X-Ray",
    "AWS Site to Site VPN": "AWS Site-to-Site VPN",
    "Amazon Augmented AI A2I": "Amazon Augmented AI (A2I)",
    "AWS Training Certification": "AWS Training and Certification",
    "AWS IoT 1 Click": "AWS IoT 1-Click",
    "AWS Elemental Appliances & Software": "AWS Elemental Appliances & Software",
    "Amazon FSx for WFS": "Amazon FSx for Windows File Server",
    "Amazon EC2 Image Builder": "EC2 Image Builder",
    "AWS Outposts family": "AWS Outposts Family",
    "AWS Outposts rack": "AWS Outposts Rack",
    "AWS Outposts servers": "AWS Outposts Servers",
    "AWS Cloud9": "AWS Cloud9",
}

# short forms people search for
ALIASES = {
    "Amazon Simple Storage Service": "S3", "Amazon Simple Storage Service Glacier": "S3 Glacier", "Amazon Simple Queue Service": "SQS",
    "Amazon Simple Notification Service": "SNS", "Amazon Simple Email Service": "SES", "Amazon Elastic Block Store": "EBS",
    "Amazon EFS": "Elastic File System", "Amazon Elastic Container Service": "ECS", "Amazon Elastic Kubernetes Service": "EKS, Kubernetes",
    "Amazon Elastic Container Registry": "ECR", "AWS Identity and Access Management": "IAM", "AWS Key Management Service": "KMS",
    "Amazon Virtual Private Cloud": "VPC", "Elastic Load Balancing": "ELB, Load Balancer", "Amazon Relational Database Service": "RDS",
    "Amazon Managed Streaming for Apache Kafka": "MSK, Kafka", "AWS Cloud Development Kit": "CDK", "AWS Command Line Interface": "CLI",
    "Amazon Route 53": "DNS", "Amazon CloudFront": "CDN", "AWS Lambda": "Serverless, Function", "Amazon EC2": "Instance, Server, VM",
    "Amazon RDS": "Relational Database Service, SQL", "AWS IAM Identity Center": "SSO, Single Sign-On", "Amazon OpenSearch Service": "Elasticsearch",
}

# the general resource icons in five languages (English: AWS's name)
GENERAL = {
    "AWS Management Console": ("AWS Management Console", "AWS Management Console", "Consola de administración de AWS", "Console di gestione AWS", "Console de gestion AWS"),
    "Alert": ("Warnung", "Alert", "Alerta", "Avviso", "Alerte"),
    "Authenticated User": ("Angemeldeter Benutzer", "Authenticated User", "Usuario autenticado", "Utente autenticato", "Utilisateur authentifié"),
    "Camera": ("Kamera", "Camera", "Cámara", "Fotocamera", "Caméra"),
    "Chat": ("Chat", "Chat", "Chat", "Chat", "Discussion"),
    "Client": ("Client", "Client", "Cliente", "Client", "Client"),
    "Cold Storage": ("Kaltspeicher", "Cold Storage", "Almacenamiento en frío", "Archiviazione a freddo", "Stockage à froid"),
    "Credentials": ("Zugangsdaten", "Credentials", "Credenciales", "Credenziali", "Identifiants"),
    "Data Stream": ("Datenstrom", "Data Stream", "Flujo de datos", "Flusso di dati", "Flux de données"),
    "Data Table": ("Datentabelle", "Data Table", "Tabla de datos", "Tabella dati", "Table de données"),
    "Database": ("Datenbank", "Database", "Base de datos", "Database", "Base de données"),
    "Disk": ("Datenträger", "Disk", "Disco", "Disco", "Disque"),
    "Document": ("Dokument", "Document", "Documento", "Documento", "Document"),
    "Documents": ("Dokumente", "Documents", "Documentos", "Documenti", "Documents"),
    "Email": ("E-Mail", "Email", "Correo electrónico", "E-mail", "E-mail"),
    "Firewall": ("Firewall", "Firewall", "Cortafuegos", "Firewall", "Pare-feu"),
    "Folder": ("Ordner", "Folder", "Carpeta", "Cartella", "Dossier"),
    "Folders": ("Ordner (mehrere)", "Folders", "Carpetas", "Cartelle", "Dossiers"),
    "Forums": ("Foren", "Forums", "Foros", "Forum", "Forums"),
    "Gear": ("Zahnrad", "Gear", "Engranaje", "Ingranaggio", "Engrenage"),
    "Generic Application": ("Anwendung", "Generic Application", "Aplicación genérica", "Applicazione generica", "Application générique"),
    "Git Repository": ("Git-Repository", "Git Repository", "Repositorio Git", "Repository Git", "Dépôt Git"),
    "Globe": ("Globus", "Globe", "Globo", "Globo", "Globe"),
    "Internet": ("Internet", "Internet", "Internet", "Internet", "Internet"),
    "Internet alt1": ("Internet (Variante 1)", "Internet alt1", "Internet (variante 1)", "Internet (variante 1)", "Internet (variante 1)"),
    "Internet alt2": ("Internet (Variante 2)", "Internet alt2", "Internet (variante 2)", "Internet (variante 2)", "Internet (variante 2)"),
    "JSON Script": ("JSON-Skript", "JSON Script", "Script JSON", "Script JSON", "Script JSON"),
    "Logs": ("Protokolle", "Logs", "Registros", "Log", "Journaux"),
    "Magnifying Glass": ("Lupe", "Magnifying Glass", "Lupa", "Lente d'ingrandimento", "Loupe"),
    "Metrics": ("Metriken", "Metrics", "Métricas", "Metriche", "Métriques"),
    "Mobile client": ("Mobiler Client", "Mobile client", "Cliente móvil", "Client mobile", "Client mobile"),
    "Multimedia": ("Multimedia", "Multimedia", "Multimedia", "Multimedia", "Multimédia"),
    "Office building": ("Bürogebäude", "Office building", "Edificio de oficinas", "Edificio per uffici", "Immeuble de bureaux"),
    "Programming Language": ("Programmiersprache", "Programming Language", "Lenguaje de programación", "Linguaggio di programmazione", "Langage de programmation"),
    "Question": ("Frage", "Question", "Pregunta", "Domanda", "Question"),
    "Recover": ("Wiederherstellen", "Recover", "Recuperar", "Ripristino", "Récupération"),
    "SAML token": ("SAML-Token", "SAML token", "Token SAML", "Token SAML", "Jeton SAML"),
    "SDK": ("SDK", "SDK", "SDK", "SDK", "SDK"),
    "Server": ("Server", "Server", "Servidor", "Server", "Serveur"),
    "Servers": ("Server (mehrere)", "Servers", "Servidores", "Server (più)", "Serveurs"),
    "Shield": ("Schild", "Shield", "Escudo", "Scudo", "Bouclier"),
    "Source Code": ("Quellcode", "Source Code", "Código fuente", "Codice sorgente", "Code source"),
    "SSL padlock": ("SSL-Schloss", "SSL padlock", "Candado SSL", "Lucchetto SSL", "Cadenas SSL"),
    "Tape storage": ("Bandspeicher", "Tape storage", "Almacenamiento en cinta", "Archiviazione su nastro", "Stockage sur bande"),
    "Toolkit": ("Werkzeugsatz", "Toolkit", "Kit de herramientas", "Kit di strumenti", "Boîte à outils"),
    "User": ("Benutzer", "User", "Usuario", "Utente", "Utilisateur"),
    "Users": ("Benutzer (mehrere)", "Users", "Usuarios", "Utenti", "Utilisateurs"),
}

# ---------------------------------------------------------------- the group frames

# (NameU, icon file stem in Architecture-Group-Icons or None, line colour (None: the icon's), fill,
#  dashed, names de, en, es, it, fr)
FRAMES = [
    ("AWS Cloud", "AWS-Cloud", "#232F3E", None, False, ("AWS Cloud", "AWS Cloud", "AWS Cloud", "AWS Cloud", "AWS Cloud")),
    ("AWS Cloud logo", "AWS-Cloud-logo", "#232F3E", None, False, ("AWS Cloud (Logo)", "AWS Cloud (logo)", "AWS Cloud (logotipo)", "AWS Cloud (logo)", "AWS Cloud (logo)")),
    ("Region", "Region", None, None, True, ("Region", "Region", "Región", "Regione", "Région")),
    ("Availability Zone", None, "#00A4A6", None, True, ("Verfügbarkeitszone", "Availability Zone", "Zona de disponibilidad", "Zona di disponibilità", "Zone de disponibilité")),
    ("AWS Account", "AWS-Account", None, None, False, ("AWS-Konto", "AWS Account", "Cuenta de AWS", "Account AWS", "Compte AWS")),
    ("VPC", "Virtual-private-cloud-VPC", None, None, False, ("VPC", "VPC", "VPC", "VPC", "VPC")),
    ("Public subnet", "Public-subnet", None, "#F2F6E8", False, ("Öffentliches Subnetz", "Public subnet", "Subred pública", "Subnet pubblica", "Sous-réseau public")),
    ("Private subnet", "Private-subnet", None, "#E6F6F7", False, ("Privates Subnetz", "Private subnet", "Subred privada", "Subnet privata", "Sous-réseau privé")),
    ("Security group", None, "#DD344C", None, False, ("Sicherheitsgruppe", "Security group", "Grupo de seguridad", "Gruppo di sicurezza", "Groupe de sécurité")),
    ("Auto Scaling group", "Auto-Scaling-group", None, None, True, ("Auto-Scaling-Gruppe", "Auto Scaling group", "Grupo de Auto Scaling", "Gruppo di Auto Scaling", "Groupe Auto Scaling")),
    ("EC2 instance contents", "EC2-instance-contents", None, None, False, ("Inhalt der EC2-Instanz", "EC2 instance contents", "Contenido de la instancia EC2", "Contenuto dell'istanza EC2", "Contenu de l'instance EC2")),
    ("Spot Fleet", "Spot-Fleet", None, None, False, ("Spot-Flotte", "Spot Fleet", "Flota de spot", "Spot Fleet", "Flotte Spot")),
    ("Server contents", "Server-contents", None, None, False, ("Inhalt des Servers", "Server contents", "Contenido del servidor", "Contenuto del server", "Contenu du serveur")),
    ("Corporate data center", "Corporate-data-center", None, None, False, ("Eigenes Rechenzentrum", "Corporate data center", "Centro de datos corporativo", "Data center aziendale", "Centre de données d'entreprise")),
    ("AWS IoT Greengrass Deployment", "AWS-IoT-Greengrass-Deployment", None, None, False, ("AWS IoT Greengrass-Bereitstellung", "AWS IoT Greengrass Deployment", "Implementación de AWS IoT Greengrass", "Distribuzione AWS IoT Greengrass", "Déploiement AWS IoT Greengrass")),
    ("Generic group", None, "#7D8998", None, True, ("Gruppe", "Generic group", "Grupo genérico", "Gruppo generico", "Groupe générique")),
]

# ---------------------------------------------------------------- the texts

KIND = {
    "service": ("AWS-Dienst", "AWS service", "Servicio de AWS", "Servizio AWS", "Service AWS"),
    "resource": ("AWS-Ressource", "AWS resource", "Recurso de AWS", "Risorsa AWS", "Ressource AWS"),
    "category": ("AWS-Kategoriesymbol", "AWS category icon", "Icono de categoría de AWS", "Icona di categoria AWS", "Icône de catégorie AWS"),
}
# French sets a space before the colon
COLON = (": ", ": ", ": ", ": ", " : ")
RESOURCE_WORD = ("Ressource", "resource", "recurso", "risorsa", "ressource")
ORIGINAL = (
    "Offizielles AWS-Symbol, unverändert (CC BY-ND 2.0).",
    "Official AWS icon, unchanged (CC BY-ND 2.0).",
    "Icono oficial de AWS, sin cambios (CC BY-ND 2.0).",
    "Icona ufficiale AWS, invariata (CC BY-ND 2.0).",
    "Icône officielle AWS, inchangée (CC BY-ND 2.0).",
)
FRAME_PROMPT = (
    "Gruppenrahmen der AWS-Architektur ({n}): Legen Sie Shapes hinein, er wächst mit. Das Symbol oben links ist das offizielle AWS-Symbol.",
    "AWS architecture group frame ({n}): drop shapes into it and it grows with them. The icon at the top left is the official AWS icon.",
    "Marco de grupo de la arquitectura de AWS ({n}): coloque formas dentro y crecerá con ellas. El icono de arriba a la izquierda es el icono oficial de AWS.",
    "Cornice di gruppo dell'architettura AWS ({n}): rilascia le forme al suo interno e cresce con esse. L'icona in alto a sinistra è l'icona ufficiale AWS.",
    "Cadre de groupe de l'architecture AWS ({n}) : déposez-y des formes, il s'agrandit avec elles. L'icône en haut à gauche est l'icône officielle AWS.",
)
FRAME_PROMPT_PLAIN = (
    "Gruppenrahmen der AWS-Architektur ({n}): Legen Sie Shapes hinein, er wächst mit.",
    "AWS architecture group frame ({n}): drop shapes into it and it grows with them.",
    "Marco de grupo de la arquitectura de AWS ({n}): coloque formas dentro y crecerá con ellas.",
    "Cornice di gruppo dell'architettura AWS ({n}): rilascia le forme al suo interno e cresce con esse.",
    "Cadre de groupe de l'architecture AWS ({n}) : déposez-y des formes, il s'agrandit avec elles.",
)
FRAME_WORDS = ("Gruppe, Rahmen, Container", "group, frame, container", "grupo, marco, contenedor", "gruppo, cornice, contenitore", "groupe, cadre, conteneur")
GROUP_NAMES = ("AWS Gruppen", "AWS Groups", "AWS Grupos", "AWS Gruppi", "AWS Groupes")

NOTICE = ("AWS Architecture Icons (Icon package {release}) © Amazon Web Services, Inc. or its affiliates. "
          "Licensed under the Creative Commons Attribution-NoDerivs 2.0 Generic licence (CC BY-ND 2.0), "
          "https://creativecommons.org/licenses/by-nd/2.0/ . The icons are unchanged; JFDiagrammer only converts "
          "their SVG drawing into shape geometry. AWS and the AWS icons are trademarks of Amazon.com, Inc. or its affiliates.")

# ---------------------------------------------------------------- reading the package


class Package:
    """the files of the package, by their path inside it ("Architecture-Service-Icons_07312026/...")"""

    def __init__(self, path):
        self.path = Path(path)
        self.files = {}
        if self.path.is_file():
            with zipfile.ZipFile(self.path) as z:
                for info in z.infolist():
                    n = info.filename
                    if n.endswith("/") or "__MACOSX" in n or not n.lower().endswith(".svg"):
                        continue
                    if info.file_size > 2_000_000:
                        raise SystemExit(f"{n}: unexpectedly large")
                    self.files[n] = z.read(info)
        elif self.path.is_dir():
            for p in sorted(self.path.rglob("*.svg")):
                rel = p.relative_to(self.path).as_posix()
                if "__MACOSX" in rel:
                    continue
                self.files[rel] = p.read_bytes()
        else:
            raise SystemExit(f"{path}: no such ZIP or folder")
        m = re.search(r"_(\d{8})/", next(iter(self.files), ""))
        self.release = m.group(1) if m else "unknown"

    def find(self, pattern):
        rx = re.compile(pattern)
        return sorted(n for n in self.files if rx.search(n))


def release_text(r):
    """07312026 -> 2026-07-31"""
    return f"{r[4:]}-{r[:2]}-{r[2:4]}" if len(r) == 8 and r.isdigit() else r


# ---------------------------------------------------------------- names


def clean_file(name):
    """a file name as it goes into the repository: no spaces, '&' spelt out"""
    return re.sub(r"[^A-Za-z0-9._-]", "", name.replace("&", "and"))


def nice(s):
    n = re.sub(r"\s+", " ", s.replace("-", " ")).strip()
    return FIX.get(n, n)


def service_name(file):
    stem = Path(file).name
    stem = re.sub(r"^Arch_", "", stem)
    stem = re.sub(r"(_Light)?_48\.svg$", "", stem)
    return nice(stem)


def resource_name(file):
    stem = Path(file).name
    stem = re.sub(r"^Res_", "", stem)
    stem = re.sub(r"\s*_48(_Light)?\.svg$", "", stem)
    parts = [nice(p) for p in stem.split("_") if p]
    # "Amazon Aurora" + "Amazon Aurora Instance" -> "Amazon Aurora Instance"
    if len(parts) == 2 and parts[1].startswith(parts[0] + " "):
        return parts[1]
    # "AWS Lambda" + "Lambda Function" -> "AWS Lambda Function", "Amazon Elastic Container Registry"
    # + "Registry" -> "Amazon Elastic Container Registry" (then marked as a resource, below)
    if len(parts) == 2:
        last = parts[0].split()[-1]
        if parts[1] == last or parts[1].startswith(last + " "):
            return parts[0] + parts[1][len(last):]
    return " ".join(parts)


def slug(s):
    return re.sub(r"_+", "_", re.sub(r"[^a-z0-9]+", "_", s.lower())).strip("_")


def q(s):
    """a value for a header line (one line)"""
    return s.replace("\n", " ").strip()


# ---------------------------------------------------------------- writing


def write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    with io.open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)


def clear():
    """remove what an earlier run wrote (aws_common/README.md stays)"""
    for d in sorted(HERE.glob("aws_*")):
        if not d.is_dir():
            continue
        for f in d.iterdir():
            if f.is_file() and not (d.name == "aws_common" and f.name == "README.md"):
                f.unlink()


def header(kind, release):
    return (f"# AWS-Original (CC BY-ND 2.0, SH-G06), {kind}; geschrieben von stencils/make_aws.py aus dem\n"
            f"# AWS-Icon-Paket {release_text(release)}: nicht von Hand ändern.  Das SVG daneben ist die Datei von AWS, unverändert.\n")


def icon_master(release, name_u, names, prompts, keywords, svg):
    out = [header("Symbol", release), f"master: {name_u}\n"]
    for k, l in enumerate(LANGS):
        out.append(f"name.{l}: {q(names[k])}\n")
    for k, l in enumerate(LANGS):
        out.append(f"prompt.{l}: {q(prompts[k])}\n")
    for k, l in enumerate(LANGS):
        out.append(f"keywords.{l}: {q(keywords[k])}\n")
    for k, l in enumerate(LANGS):
        out.append(f"text.{l}: {q(names[k])}\n")
    out.append("line_style: Connector\n")
    out.append(f"svg: {svg}\n")
    out.append("include: ../aws_common/icon.inc\n")
    return "".join(out)


ICON_INC = """# AWS-Symbole (JD32, make_aws.py): Größe, Text und Verbindungspunkte aller AWS-Symbole.
# 15 x 15 mm (US 0,6 in), nur gleichmäßig skalierbar (LockAspect: die Symbole bleiben, wie AWS sie
# zeichnet, F3/NO-14).  Der Name steht mittig unter dem Symbol; vier Verbindungspunkte auf den
# Seitenmitten, die Richtung ins Symbol (unten, rechts, oben, links).
[Shape]
Width = 15 mm
Width.us = 0.6 in
Height = 15 mm
Height.us = 0.6 in
LockAspect = 1
# Designs ändern die Symbole nicht (F3): Visio gab ihnen sonst den Schatten seines Designs (über die
# Formatvorlage, deshalb auch ShdwPattern 0); das Bauwerkzeug gibt beides an die Untershapes weiter
LockThemeEffects = 1
ShdwPattern = 0
# der Name in der Schrift der Verbinder-Liste: dunkel auf der Seite auch in Designs, die auf Shapes
# weiß schreiben (Kontrast; wie die Arbeitsfluss-Symbole, JD27); keine Pfeilspitzen
QuickStyleType = 3
QuickStyleFontMatrix = 100
QuickStyleFillMatrix = 100
QuickStyleLineMatrix = 100
BeginArrow = 0
EndArrow = 0
TxtWidth = 32 mm
TxtWidth.us = 1.25 in
TxtHeight = 8 mm
TxtHeight.us = 0.3 in
TxtPinX = Width*0.5
TxtPinY = 0 mm
TxtLocPinX = TxtWidth*0.5
TxtLocPinY = TxtHeight
VerticalAlign = 0
ShapeSplit = 1

[Connection]
Row  X = Width*0.5; Y = 0; DirX = 0; DirY = 1
Row  X = Width; Y = Height*0.5; DirX = -1; DirY = 0
Row  X = Width*0.5; Y = Height; DirX = 0; DirY = -1
Row  X = 0; Y = Height*0.5; DirX = 1; DirY = 0
"""

FRAME_INC = """# AWS-Gruppenrahmen (JD32, make_aws.py): Container wie der Teamrahmen (JD28).  Rahmen und Name
# in der Farbe der AWS-Gruppe (begründete Ausnahme von „keine Farben im Master“: die Gruppen
# unterscheiden sich durch ihre Farbe, wie in AWS' eigenen Diagrammen), das AWS-Gruppensymbol
# oben links (Teil Icon, unverändert), der Name rechts daneben.  DisplayMode 1: die Fläche der
# Subnetze liegt hinter dem Symbol.  ObjType 4: Verbinder laufen über den Rahmen hinweg.
[Shape]
ObjType = 4
DisplayMode = 1
SelectMode = 0
# kein Schatten aus dem Design (Rahmen und Gruppensymbol bleiben, wie AWS sie zeigt)
LockThemeEffects = 1
ShdwPattern = 0
LineWeight = 1 pt
TxtWidth = MAX(Width-User.Icon-User.Pad*2,0.04 in)
TxtHeight = User.JFD_HeadingSize
TxtPinX = User.Icon+User.Pad+TxtWidth*0.5
TxtPinY = Height-User.JFD_HeadingSize*0.5
TxtLocPinX = TxtWidth*0.5
TxtLocPinY = TxtHeight*0.5
VerticalAlign = 1
LeftMargin = 0 mm
RightMargin = 0 mm

[User]
msvStructureType:                 Value = "Container"
msvShapeCategories:               Value = "AWSGroup"
msvSDContainerMargin:             Value = 5 mm
                                  Value.us = 0.2 in
msvSDContainerResize:             Value = 1
msvSDContainerLocked:             Value = FALSE
msvSDContainerNoHighlight:        Value = FALSE
msvSDContainerNoRibbon:           Value = FALSE
msvSDContainerStyle:              Value = 1
msvSDContainerStyleCount:         Value = 1
msvSDHeadingStyle:                Value = 1
msvSDHeadingStyleCount:           Value = 1
msvSDContainerRequiredCategories: Value = ""
msvSDContainerExcludedCategories: Value = "DoNotContain"
JFD_HeadingEdge:                  Value = "Top"
JFD_HeadingSize:                  Value = GUARD(MAX(User.Icon,6 mm,TEXTHEIGHT(TheText,Width)))
                                  Value.us = GUARD(MAX(User.Icon,0.25 in,TEXTHEIGHT(TheText,Width)))
# der Abstand des Namens zum Symbol bzw. zum Rahmen
Pad:                              Value = 2 mm
                                  Value.us = 0.08 in

[Connection]
Row  X = Width*0.5; Y = 0; DirX = 0; DirY = 1
Row  X = Width; Y = Height*0.5; DirX = -1; DirY = 0
Row  X = Width*0.5; Y = Height; DirX = 0; DirY = -1
Row  X = 0; Y = Height*0.5; DirX = 1; DirY = 0

[Paragraph]
Row  HorzAlign = 0
"""


def frame_master(release, f, color, icon_file):
    name_u, icon, _, fill, dashed, names = f
    out = [header("Gruppenrahmen", release), f"master: {name_u}\n"]
    for k, l in enumerate(LANGS):
        out.append(f"name.{l}: {names[k]}\n")
    for k, l in enumerate(LANGS):
        tpl = FRAME_PROMPT if icon else FRAME_PROMPT_PLAIN
        out.append(f"prompt.{l}: {tpl[k].format(n=names[k])}\n")
    for k, l in enumerate(LANGS):
        out.append(f"keywords.{l}: {names[k]}, AWS, {FRAME_WORDS[k]}\n")
    for k, l in enumerate(LANGS):
        out.append(f"text.{l}: {names[k]}\n")
    out.append("include: ../aws_common/frame.inc\n\n[Shape]\n")
    small = name_u in ("Public subnet", "Private subnet", "Security group", "Availability Zone")
    out.append("Width = 70 mm\nWidth.us = 2.75 in\nHeight = 45 mm\nHeight.us = 1.75 in\n" if small else
               "Width = 120 mm\nWidth.us = 4.75 in\nHeight = 80 mm\nHeight.us = 3.25 in\n")
    out.append(f"LineColor = {color}\nLinePattern = {2 if dashed else 1}\n")
    if fill:
        out.append(f"FillForegnd = {fill}\nFillBkgnd = {fill}\nFillPattern = 1\n")
    out.append("\n[User]\n")
    if icon:
        out.append("Icon:                             Value = 8 mm\n                                  Value.us = 0.3 in\n")
    else:
        out.append("Icon:                             Value = 0 mm\n                                  Value.us = 0 in\n")
    out.append(f"\n[Character]\nRow  Color = {color}; Size = 9 pt\n")
    out.append("\n# der Rahmen" + (" mit der Fläche des Subnetzes" if fill else "") + "\n[Geometry]\n")
    if not fill:
        out.append("NoFill = TRUE\n")
    out.append("MoveTo  X = 0; Y = 0\nLineTo  X = Width; Y = 0\nLineTo  X = Width; Y = Height\n"
               "LineTo  X = 0; Y = Height\nLineTo  X = Geometry1.X1; Y = Geometry1.Y1\n")
    if icon:
        out.append(f"\n[Part Icon]\nsvg: {icon_file}\n\n[Shape]\n"
                   "PinX = GUARD(Sheet.1!User.Icon*0.5)\nPinY = GUARD(Sheet.1!Height-Sheet.1!User.Icon*0.5)\n"
                   "Width = GUARD(Sheet.1!User.Icon)\nHeight = GUARD(Sheet.1!User.Icon)\n"
                   "LocPinX = GUARD(Width*0.5)\nLocPinY = GUARD(Height*0.5)\nLockThemeEffects = 1\nShdwPattern = 0\n")
    return "".join(out)


def main():
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    pkg = Package(sys.argv[1])
    release = pkg.release
    clear()
    manifest = []

    def copy(src, folder):
        name = clean_file(Path(src).name)
        data = pkg.files[src]
        (HERE / folder).mkdir(parents=True, exist_ok=True)
        (HERE / folder / name).write_bytes(data)
        manifest.append(f"{folder}/{name}  {hashlib.sha256(data).hexdigest()}  {src}")
        return name

    write(COMMON / "icon.inc", ICON_INC)
    write(COMMON / "frame.inc", FRAME_INC)
    notice = NOTICE.format(release=release_text(release))
    total = 0
    for key, folder, stem, sh, names in CATEGORIES:
        cname = cat_names(key)
        entries = []  # (order, NameU, names, kind, svg source)
        svc = pkg.find(rf"^Architecture-Service-Icons_\d+/Arch_{re.escape(key)}/48/[^/]*\.svg$")
        svc = [s for s in svc if "_Dark_" not in s]
        first = FIRST.get(key, [])
        for s in svc:
            n = service_name(s)
            order = (0, first.index(n), n) if n in first else (1, 0, n.lower())
            entries.append((order, n, (n,) * 5, "service", s))
        res_keys = [key] + [k for k, v in RES_KEYS.items() if v == key]
        for rk in res_keys:
            for s in pkg.find(rf"^Resource-Icons_\d+/Res_{re.escape(rk)}/.*\.svg$"):
                if "_Dark" in s or "Res_48_Dark" in s:
                    continue
                n = resource_name(s)
                tr = GENERAL.get(n) if key == "General-Icons" else None
                if key == "General-Icons" and tr is None:
                    raise SystemExit(f"{s}: no translation of the general icon {n!r} (GENERAL)")
                order = (0 if key == "General-Icons" else 2, 0, n.lower())
                # a resource named like a service of the stencil ("Amazon EC2 Auto Scaling") says so
                if tr is None and any(e[1] == n and e[3] == "service" for e in entries):
                    tr = tuple(f"{n} ({w})" for w in RESOURCE_WORD)
                    n = tr[1]
                entries.append((order, n, tr or (n,) * 5, "resource", s))
        for ck in [key] + [k for k, v in CAT_EXTRA.items() if v == key]:
            for s in pkg.find(rf"^Category-Icons_\d+/Arch-Category_48/Arch-Category_{re.escape(ck)}_48\.svg$"):
                cn = cat_names(ck) if ck == key else CAT_EXTRA_NAMES[ck]
                entries.append(((3, 0, ck), f"{cn[1]} (category)", cn, "category", s))
        if not entries:
            raise SystemExit(f"category {key}: nothing in the package")
        entries.sort(key=lambda e: e[0])
        masters, used_nu, used_stem = [], set(), set()
        for order, nu, nm, kind, src in entries:
            base_nu = nu
            k = 2
            while nu in used_nu:
                nu = f"{base_nu} {k}"
                k += 1
            used_nu.add(nu)
            ms = {"service": "svc", "resource": "res", "category": "cat"}[kind] + "_" + slug(nu)
            ms = ms[:60]
            while ms in used_stem:
                ms += "_x"
            used_stem.add(ms)
            svg = copy(src, folder)
            if kind == "category":
                prompts = [f"{nm[i]}{COLON[i]}{KIND['category'][i]}. {ORIGINAL[i]}" for i in range(5)]
            else:
                prompts = [f"{nm[i]}{COLON[i]}{KIND[kind][i]} ({cname[i]}). {ORIGINAL[i]}" for i in range(5)]
            alias = ALIASES.get(nm[1], "")
            words = re.sub(r"[()]", "", nm[1]).split()
            kw = []
            for i in range(5):
                parts = [nm[i]] + ([alias] if alias else []) + ["AWS", cname[i]] + [w for w in words if w not in ("AWS", "Amazon") and len(w) > 2][:4]
                seen, uniq = set(), []
                for p in parts:
                    if p.lower() not in seen:
                        seen.add(p.lower())
                        uniq.append(p)
                kw.append(", ".join(uniq))
            write(HERE / folder / f"{ms}.master", icon_master(release, nu, nm, prompts, kw, svg))
            masters.append(ms)
        quick = min(6, sum(1 for e in entries if e[3] == "service") or min(6, len(entries)))
        st = [f"# {names[0]} ({sh}, JD32): AWS-Original (CC BY-ND 2.0), geschrieben von make_aws.py aus dem\n",
              f"# AWS-Icon-Paket {release_text(release)}; nicht von Hand ändern.\n",
              f"stencil: {names[1]}\nfile: {stem}\n"]
        for i, l in enumerate(LANGS):
            st.append(f"name.{l}: {names[i]}\n")
        st.append(f"category: aws\nmasters: {', '.join(masters)}\nquick: {quick}\nlanguage: en\nnotice: {notice}\n")
        write(HERE / folder / "stencil.txt", "".join(st))
        total += len(masters)
        print(f"{folder}: {len(masters)} masters")
    # the group frames
    folder = "aws_groups"
    masters = []
    for f in FRAMES:
        name_u, icon, color, fill, dashed, names = f
        icon_file = None
        if icon:
            src = pkg.find(rf"^Architecture-Group-Icons_\d+/{re.escape(icon)}_32\.svg$")
            if len(src) != 1:
                raise SystemExit(f"group icon {icon}: {src}")
            icon_file = copy(src[0], folder)
            if color is None:
                m = re.search(rb'<rect[^>]*fill="(#[0-9A-Fa-f]{6})"', pkg.files[src[0]])
                if not m:
                    raise SystemExit(f"{src[0]}: no background colour")
                color = m.group(1).decode().upper()
        ms = "grp_" + slug(name_u)
        write(HERE / folder / f"{ms}.master", frame_master(release, f, color, icon_file))
        masters.append(ms)
    st = ["# AWS-Gruppenrahmen (SH-107, JD32): Container mit den Gruppensymbolen aus dem AWS-Icon-Paket\n",
          f"# {release_text(release)} (AWS-Original, CC BY-ND 2.0); geschrieben von make_aws.py, nicht von Hand ändern.\n",
          "stencil: AWS Groups\nfile: awsgrp\n"]
    for i, l in enumerate(LANGS):
        st.append(f"name.{l}: {GROUP_NAMES[i]}\n")
    st.append(f"category: aws\nmasters: {', '.join(masters)}\nquick: 8\nlanguage: en\nnotice: {notice}\n")
    write(HERE / folder / "stencil.txt", "".join(st))
    total += len(masters)
    print(f"{folder}: {len(masters)} masters")
    manifest.sort()
    write(COMMON / "manifest.txt",
          f"# The AWS icons in stencils/aws_*: copied unchanged by make_aws.py from the AWS Architecture Icons\n"
          f"# package {release_text(release)} ({pkg.path.name}); file, SHA-256, path in the package.\n"
          + "\n".join(manifest) + "\n")
    print(f"{total} masters, {len(manifest)} files from the package {release_text(release)}")


if __name__ == "__main__":
    main()
