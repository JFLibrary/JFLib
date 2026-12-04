#!/usr/bin/env python3
"""make_kubernetes.py -- the Kubernetes stencil of JFDiagrammer (JD34, SH-E01) from the official
Kubernetes icon set.

    python -I apps/JFDiagrammer/stencils/make_kubernetes.py ICONS

ICONS is a folder with the files of github.com/kubernetes/community, folder icons/, at the commit
named in SOURCE below:

    ICONS/resources/<name>.svg       from icons/svg/resources/unlabeled/
    ICONS/infrastructure/<name>.svg  from icons/svg/infrastructure_components/unlabeled/
    ICONS/control_plane/<name>.svg   from icons/svg/control_plane_components/labeled/
    ICONS/LICENSE                    the repository's LICENSE (Apache-2.0)

The script

  - copies the SVG files of the resources and the infrastructure byte for byte into
    stencils/kubernetes/ (the user's choice for SH-E01: the originals, 2026-12-04),
  - writes modified files for the six control plane components: they exist only labeled, the short
    label ("api", "sched" ...) as SVG text, which the stencil build does not read; <name>-nolabel.svg
    is the icon without its label (a notice in each file says so, Apache-2.0 section 4 b), the
    masters name the component under the icon,
  - adds the Helm chart (k8s_common/helm-chart.svg: the heptagon of pod.svg with an own sign; not
    the Helm logo), copied into the stencil folder like the others,
  - writes the masters, stencil.txt and k8s_common/ (icon.inc, frame.inc, manifest.txt with the
    SHA-256 of every file and where it came from; LICENSE-Apache-2.0.txt is copied from ICONS).

stencil.txt carries the attribution as `notice:` (the stencil build's key from JD32: the document
property "Kommentare" of the built stencil, which JFDiagrammer shows under Datei › Info).

Run it again with a newer commit to bring a new release in: it removes what it wrote (every file in
stencils/kubernetes/, the generated files of k8s_common/) and writes everything anew.  Do not edit
the generated files by hand.  README.md and helm-chart.svg in k8s_common/ are sources, not output.

The icon folder is foreign data: this script only reads it, runs nothing from it and writes only
below stencils/.
"""

import hashlib
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
FOLDER = HERE / "kubernetes"
COMMON = HERE / "k8s_common"
LANGS = ("de", "en", "es", "it", "fr")
GEN = "# Erzeugt von stencils/make_kubernetes.py (JD34) -- nicht von Hand ändern.\n"
SOURCE = "github.com/kubernetes/community, icons/ at commit a620d469b204a55912856084eae1f92a299b4852 (2026-11-18)"
# the icons' aspect: width x height of their viewBox (all the same)
VB_W, VB_H = 18.035334, 17.500378


def T(de, en, es, it, fr):
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


def tr(table, key):
    return "".join(f"{key}.{l}: {table[l]}\n" for l in LANGS)


def same(word):
    return T(word, word, word, word, word)


# ---------------------------------------------------------------- the icons

# kinds for the QuickInfo
K_RES = T("Kubernetes-Ressource", "Kubernetes resource", "Recurso de Kubernetes", "Risorsa Kubernetes", "Ressource Kubernetes")
K_INFRA = T("Kubernetes-Infrastruktur", "Kubernetes infrastructure", "Infraestructura de Kubernetes", "Infrastruttura Kubernetes", "Infrastructure Kubernetes")
K_CP = T("Komponente der Steuerungsebene", "Control plane component", "Componente del plano de control", "Componente del piano di controllo", "Composant du plan de contrôle")
ORIGINAL = T("Offizielles Kubernetes-Symbol (Apache-2.0).", "Official Kubernetes icon (Apache-2.0).", "Icono oficial de Kubernetes (Apache-2.0).",
             "Icona ufficiale di Kubernetes (Apache-2.0).", "Icône officielle de Kubernetes (Apache-2.0).")
ORIGINAL_CP = T("Offizielles Kubernetes-Symbol ohne seine Kurzbeschriftung (Apache-2.0).", "Official Kubernetes icon without its short label (Apache-2.0).",
                "Icono oficial de Kubernetes sin su etiqueta corta (Apache-2.0).", "Icona ufficiale di Kubernetes senza la sua etichetta breve (Apache-2.0).",
                "Icône officielle de Kubernetes sans son étiquette courte (Apache-2.0).")
OWN = T("Eigene Zeichnung im Stil der Kubernetes-Symbole, nicht das Helm-Logo.", "An own drawing in the style of the Kubernetes icons, not the Helm logo.",
        "Dibujo propio al estilo de los iconos de Kubernetes, no el logotipo de Helm.", "Disegno proprio nello stile delle icone di Kubernetes, non il logo di Helm.",
        "Dessin propre dans le style des icônes Kubernetes, pas le logo de Helm.")

# (file stem of the master, source folder, svg, NameU, names, description, keywords); the first six
# are the quick shapes
ICONS = [
    ("pod", "resources", "pod.svg", "Pod", same("Pod"),
     T("Die kleinste Einheit: ein oder mehrere Container, die zusammen laufen.", "The smallest unit: one or more containers that run together.",
       "La unidad más pequeña: uno o varios contenedores que se ejecutan juntos.", "L'unità più piccola: uno o più container eseguiti insieme.",
       "La plus petite unité : un ou plusieurs conteneurs exécutés ensemble."),
     T("Container, Workload", "container, workload", "contenedor, carga de trabajo", "container, carico di lavoro", "conteneur, charge de travail")),
    ("deployment", "resources", "deploy.svg", "Deployment", same("Deployment"),
     T("Hält eine Anzahl gleicher Pods am Laufen und rollt neue Versionen aus.", "Keeps a number of identical pods running and rolls out new versions.",
       "Mantiene en marcha un número de pods iguales y despliega nuevas versiones.", "Mantiene in esecuzione un numero di pod uguali e distribuisce nuove versioni.",
       "Maintient un nombre de pods identiques en marche et déploie les nouvelles versions."),
     T("Bereitstellung, Rollout, Workload", "rollout, workload, release", "despliegue, rollout, carga de trabajo", "rilascio, rollout, carico di lavoro", "déploiement, rollout, charge de travail")),
    ("service", "resources", "svc.svg", "Service", same("Service"),
     T("Eine feste Adresse für eine Gruppe von Pods, verteilt die Last.", "A stable address for a group of pods; spreads the load.",
       "Una dirección estable para un grupo de pods; reparte la carga.", "Un indirizzo stabile per un gruppo di pod; distribuisce il carico.",
       "Une adresse stable pour un groupe de pods ; répartit la charge."),
     T("Dienst, Lastverteilung, Netzwerk, svc", "load balancing, network, svc", "servicio, balanceo de carga, red, svc", "servizio, bilanciamento del carico, rete, svc", "service, répartition de charge, réseau, svc")),
    ("ingress", "resources", "ing.svg", "Ingress", same("Ingress"),
     T("Leitet HTTP- und HTTPS-Zugriffe von außen zu Services.", "Routes HTTP and HTTPS traffic from outside to services.",
       "Dirige el tráfico HTTP y HTTPS del exterior a los servicios.", "Instrada il traffico HTTP e HTTPS dall'esterno ai servizi.",
       "Achemine le trafic HTTP et HTTPS de l'extérieur vers les services."),
     T("Eingang, HTTP, HTTPS, Routing, ing", "entry, HTTP, HTTPS, routing, ing", "entrada, HTTP, HTTPS, enrutamiento, ing", "ingresso, HTTP, HTTPS, instradamento, ing", "entrée, HTTP, HTTPS, routage, ing")),
    ("configmap", "resources", "cm.svg", "ConfigMap", same("ConfigMap"),
     T("Einstellungen als Schlüssel und Werte für Pods.", "Settings as keys and values for pods.", "Ajustes como claves y valores para los pods.",
       "Impostazioni come chiavi e valori per i pod.", "Paramètres sous forme de clés et de valeurs pour les pods."),
     T("Konfiguration, Einstellungen, cm", "configuration, settings, cm", "configuración, ajustes, cm", "configurazione, impostazioni, cm", "configuration, paramètres, cm")),
    ("secret", "resources", "secret.svg", "Secret", same("Secret"),
     T("Vertrauliche Daten wie Kennwörter, Schlüssel und Zertifikate.", "Confidential data such as passwords, keys and certificates.",
       "Datos confidenciales como contraseñas, claves y certificados.", "Dati riservati come password, chiavi e certificati.",
       "Données confidentielles comme mots de passe, clés et certificats."),
     T("Geheimnis, Kennwort, Schlüssel, Zertifikat", "password, key, certificate, credentials", "secreto, contraseña, clave, certificado", "segreto, password, chiave, certificato", "secret, mot de passe, clé, certificat")),
    ("replicaset", "resources", "rs.svg", "ReplicaSet", same("ReplicaSet"),
     T("Sorgt dafür, dass eine Anzahl gleicher Pods läuft; meist von einem Deployment verwaltet.", "Makes sure a number of identical pods runs; usually managed by a deployment.",
       "Garantiza que se ejecute un número de pods iguales; normalmente lo gestiona un deployment.", "Garantisce che giri un numero di pod uguali; di solito gestito da un deployment.",
       "Garantit qu'un nombre de pods identiques s'exécute ; géré en général par un deployment."),
     T("Replikate, Workload, rs", "replicas, workload, rs", "réplicas, carga de trabajo, rs", "repliche, carico di lavoro, rs", "réplicas, charge de travail, rs")),
    ("statefulset", "resources", "sts.svg", "StatefulSet", same("StatefulSet"),
     T("Pods mit fester Identität und eigenem Speicher, etwa für Datenbanken.", "Pods with a fixed identity and their own storage, e.g. for databases.",
       "Pods con identidad fija y almacenamiento propio, p. ej. para bases de datos.", "Pod con identità fissa e memoria propria, ad es. per i database.",
       "Pods à identité fixe avec leur propre stockage, p. ex. pour les bases de données."),
     T("zustandsbehaftet, Datenbank, Workload, sts", "stateful, database, workload, sts", "con estado, base de datos, carga de trabajo, sts", "con stato, database, carico di lavoro, sts", "avec état, base de données, charge de travail, sts")),
    ("daemonset", "resources", "ds.svg", "DaemonSet", same("DaemonSet"),
     T("Ein Pod auf jedem Knoten, etwa für Protokolle oder Überwachung.", "One pod on every node, e.g. for logging or monitoring.",
       "Un pod en cada nodo, p. ej. para registros o supervisión.", "Un pod su ogni nodo, ad es. per log o monitoraggio.",
       "Un pod sur chaque nœud, p. ex. pour la journalisation ou la surveillance."),
     T("Daemon, Knoten, Überwachung, ds", "daemon, node, monitoring, ds", "daemon, nodo, supervisión, ds", "daemon, nodo, monitoraggio, ds", "démon, nœud, surveillance, ds")),
    ("job", "resources", "job.svg", "Job", same("Job"),
     T("Führt Pods aus, bis eine Aufgabe erledigt ist.", "Runs pods until a task is done.", "Ejecuta pods hasta que una tarea termina.",
       "Esegue pod finché un'attività è completata.", "Exécute des pods jusqu'à ce qu'une tâche soit terminée."),
     T("Aufgabe, Stapel, Batch", "task, batch", "tarea, lote, batch", "attività, batch", "tâche, lot, batch")),
    ("cronjob", "resources", "cronjob.svg", "CronJob", same("CronJob"),
     T("Startet Jobs nach einem Zeitplan.", "Starts jobs on a schedule.", "Inicia jobs según un horario.", "Avvia job secondo una pianificazione.",
       "Lance des jobs selon un planning."),
     T("Zeitplan, Cron, geplant", "schedule, cron, timed", "horario, cron, programado", "pianificazione, cron, programmato", "planning, cron, planifié")),
    ("hpa", "resources", "hpa.svg", "HorizontalPodAutoscaler", same("HorizontalPodAutoscaler"),
     T("Passt die Zahl der Pods der Last an.", "Adjusts the number of pods to the load.", "Ajusta el número de pods a la carga.",
       "Adatta il numero di pod al carico.", "Adapte le nombre de pods à la charge."),
     T("Skalierung, automatisch, hpa", "scaling, autoscaling, hpa", "escalado, automático, hpa", "scalabilità, automatico, hpa", "mise à l'échelle, automatique, hpa")),
    ("vpa", "resources", "vpa.svg", "VerticalPodAutoscaler", same("VerticalPodAutoscaler"),
     T("Passt CPU und Speicher der Pods ihrem Bedarf an.", "Adjusts the pods' CPU and memory to their needs.", "Ajusta la CPU y la memoria de los pods a sus necesidades.",
       "Adatta CPU e memoria dei pod al loro fabbisogno.", "Adapte le processeur et la mémoire des pods à leurs besoins."),
     T("Skalierung, Ressourcen, vpa", "scaling, resources, vpa", "escalado, recursos, vpa", "scalabilità, risorse, vpa", "mise à l'échelle, ressources, vpa")),
    ("volume", "resources", "vol.svg", "Volume", same("Volume"),
     T("Ein Speicher, den die Container eines Pods einbinden.", "Storage that the containers of a pod mount.", "Almacenamiento que montan los contenedores de un pod.",
       "Memoria che i container di un pod montano.", "Un stockage que montent les conteneurs d'un pod."),
     T("Speicher, Laufwerk, vol", "storage, disk, vol", "almacenamiento, disco, vol", "memoria, disco, vol", "stockage, disque, vol")),
    ("persistentvolume", "resources", "pv.svg", "PersistentVolume", same("PersistentVolume"),
     T("Ein Speicher im Cluster, der Pods überdauert.", "Storage in the cluster that outlives pods.", "Almacenamiento del clúster que sobrevive a los pods.",
       "Memoria nel cluster che sopravvive ai pod.", "Un stockage du cluster qui survit aux pods."),
     T("Speicher, dauerhaft, pv", "storage, persistent, pv", "almacenamiento, persistente, pv", "memoria, persistente, pv", "stockage, persistant, pv")),
    ("persistentvolumeclaim", "resources", "pvc.svg", "PersistentVolumeClaim", same("PersistentVolumeClaim"),
     T("Die Anforderung eines Pods an dauerhaften Speicher.", "A pod's request for persistent storage.", "La solicitud de almacenamiento persistente de un pod.",
       "La richiesta di memoria persistente di un pod.", "La demande de stockage persistant d'un pod."),
     T("Speicher, Anforderung, pvc", "storage, claim, pvc", "almacenamiento, solicitud, pvc", "memoria, richiesta, pvc", "stockage, demande, pvc")),
    ("storageclass", "resources", "sc.svg", "StorageClass", same("StorageClass"),
     T("Eine Art von Speicher, aus der Volumes bei Bedarf entstehen.", "A kind of storage from which volumes are created on demand.",
       "Un tipo de almacenamiento del que se crean volúmenes a demanda.", "Un tipo di memoria da cui i volumi vengono creati su richiesta.",
       "Un type de stockage à partir duquel les volumes sont créés à la demande."),
     T("Speicherklasse, Speicher, sc", "storage class, storage, sc", "clase de almacenamiento, almacenamiento, sc", "classe di memoria, memoria, sc", "classe de stockage, stockage, sc")),
    ("namespace", "resources", "ns.svg", "Namespace", same("Namespace"),
     T("Ein abgegrenzter Bereich im Cluster für Namen, Rechte und Kontingente.", "A separate area in the cluster for names, permissions and quotas.",
       "Un área separada del clúster para nombres, permisos y cuotas.", "Un'area separata nel cluster per nomi, permessi e quote.",
       "Un espace séparé du cluster pour les noms, les droits et les quotas."),
     T("Namensraum, Bereich, ns", "namespace, area, ns", "espacio de nombres, área, ns", "spazio dei nomi, area, ns", "espace de noms, zone, ns")),
    ("endpoints", "resources", "ep.svg", "Endpoints", same("Endpoints"),
     T("Die Adressen der Pods hinter einem Service.", "The addresses of the pods behind a service.", "Las direcciones de los pods detrás de un servicio.",
       "Gli indirizzi dei pod dietro un servizio.", "Les adresses des pods derrière un service."),
     T("Endpunkte, Adressen, ep", "addresses, ep", "puntos finales, direcciones, ep", "endpoint, indirizzi, ep", "points de terminaison, adresses, ep")),
    ("networkpolicy", "resources", "netpol.svg", "NetworkPolicy", same("NetworkPolicy"),
     T("Regeln, welche Pods miteinander sprechen dürfen.", "Rules for which pods may talk to each other.", "Reglas sobre qué pods pueden comunicarse entre sí.",
       "Regole su quali pod possono comunicare tra loro.", "Règles indiquant quels pods peuvent communiquer entre eux."),
     T("Netzwerkrichtlinie, Firewall, netpol", "network policy, firewall, netpol", "política de red, cortafuegos, netpol", "criterio di rete, firewall, netpol", "règle réseau, pare-feu, netpol")),
    ("serviceaccount", "resources", "sa.svg", "ServiceAccount", same("ServiceAccount"),
     T("Eine Identität für Prozesse in Pods.", "An identity for processes in pods.", "Una identidad para los procesos de los pods.",
       "Un'identità per i processi nei pod.", "Une identité pour les processus des pods."),
     T("Dienstkonto, Identität, sa", "service account, identity, sa", "cuenta de servicio, identidad, sa", "account di servizio, identità, sa", "compte de service, identité, sa")),
    ("role", "resources", "role.svg", "Role", same("Role"),
     T("Rechte in einem Namespace.", "Permissions in a namespace.", "Permisos en un namespace.", "Permessi in un namespace.", "Droits dans un namespace."),
     T("Rolle, Rechte, RBAC", "role, permissions, RBAC", "rol, permisos, RBAC", "ruolo, permessi, RBAC", "rôle, droits, RBAC")),
    ("clusterrole", "resources", "c-role.svg", "ClusterRole", same("ClusterRole"),
     T("Rechte im ganzen Cluster.", "Permissions in the whole cluster.", "Permisos en todo el clúster.", "Permessi nell'intero cluster.", "Droits dans tout le cluster."),
     T("Clusterrolle, Rechte, RBAC", "cluster role, permissions, RBAC", "rol del clúster, permisos, RBAC", "ruolo del cluster, permessi, RBAC", "rôle de cluster, droits, RBAC")),
    ("rolebinding", "resources", "rb.svg", "RoleBinding", same("RoleBinding"),
     T("Gibt Nutzern, Gruppen oder Dienstkonten die Rechte einer Rolle in einem Namespace.", "Grants users, groups or service accounts the permissions of a role in a namespace.",
       "Otorga a usuarios, grupos o cuentas de servicio los permisos de un rol en un namespace.", "Concede a utenti, gruppi o account di servizio i permessi di un ruolo in un namespace.",
       "Accorde aux utilisateurs, groupes ou comptes de service les droits d'un rôle dans un namespace."),
     T("Rollenbindung, Rechte, RBAC, rb", "role binding, permissions, RBAC, rb", "vinculación de rol, permisos, RBAC, rb", "associazione di ruolo, permessi, RBAC, rb", "liaison de rôle, droits, RBAC, rb")),
    ("clusterrolebinding", "resources", "crb.svg", "ClusterRoleBinding", same("ClusterRoleBinding"),
     T("Gibt Nutzern, Gruppen oder Dienstkonten die Rechte einer Clusterrolle im ganzen Cluster.", "Grants users, groups or service accounts the permissions of a cluster role in the whole cluster.",
       "Otorga a usuarios, grupos o cuentas de servicio los permisos de un rol del clúster en todo el clúster.", "Concede a utenti, gruppi o account di servizio i permessi di un ruolo del cluster nell'intero cluster.",
       "Accorde aux utilisateurs, groupes ou comptes de service les droits d'un rôle de cluster dans tout le cluster."),
     T("Clusterrollenbindung, Rechte, RBAC, crb", "cluster role binding, permissions, RBAC, crb", "vinculación de rol del clúster, permisos, RBAC, crb", "associazione di ruolo del cluster, permessi, RBAC, crb", "liaison de rôle de cluster, droits, RBAC, crb")),
    ("user", "resources", "user.svg", "User", same("User"),
     T("Ein Mensch, der auf den Cluster zugreift.", "A person who accesses the cluster.", "Una persona que accede al clúster.", "Una persona che accede al cluster.",
       "Une personne qui accède au cluster."),
     T("Nutzer, Benutzer, Person", "user, person", "usuario, persona", "utente, persona", "utilisateur, personne")),
    ("group", "resources", "group.svg", "Group", same("Group"),
     T("Eine Gruppe von Nutzern.", "A group of users.", "Un grupo de usuarios.", "Un gruppo di utenti.", "Un groupe d'utilisateurs."),
     T("Gruppe, Nutzer, Team", "group, users, team", "grupo, usuarios, equipo", "gruppo, utenti, team", "groupe, utilisateurs, équipe")),
    ("resourcequota", "resources", "quota.svg", "ResourceQuota", same("ResourceQuota"),
     T("Obergrenzen für Ressourcen in einem Namespace.", "Upper limits for resources in a namespace.", "Límites superiores de recursos en un namespace.",
       "Limiti superiori per le risorse in un namespace.", "Plafonds de ressources dans un namespace."),
     T("Kontingent, Grenze, Quota", "quota, limit", "cuota, límite", "quota, limite", "quota, limite")),
    ("limitrange", "resources", "limits.svg", "LimitRange", same("LimitRange"),
     T("Vorgaben und Grenzen für einzelne Pods und Container.", "Defaults and limits for single pods and containers.",
       "Valores por defecto y límites para pods y contenedores individuales.", "Valori predefiniti e limiti per singoli pod e container.",
       "Valeurs par défaut et limites pour les pods et conteneurs."),
     T("Grenzwerte, Vorgaben, limits", "limits, defaults", "límites, valores por defecto", "limiti, valori predefiniti", "limites, valeurs par défaut")),
    ("crd", "resources", "crd.svg", "CustomResourceDefinition", same("CustomResourceDefinition"),
     T("Erweitert Kubernetes um eigene Ressourcenarten.", "Extends Kubernetes with resource kinds of your own.", "Amplía Kubernetes con tipos de recursos propios.",
       "Estende Kubernetes con tipi di risorse propri.", "Étend Kubernetes avec vos propres types de ressources."),
     T("eigene Ressource, Erweiterung, Operator, crd", "custom resource, extension, operator, crd", "recurso propio, extensión, operador, crd", "risorsa personalizzata, estensione, operatore, crd", "ressource personnalisée, extension, opérateur, crd")),
    ("node", "infrastructure", "node.svg", "Node", T("Knoten (Node)", "Node", "Nodo", "Nodo", "Nœud"),
     T("Ein Rechner, auf dem Pods laufen: eine Maschine oder eine virtuelle Maschine.", "A machine pods run on: a computer or a virtual machine.",
       "Una máquina donde se ejecutan pods: un ordenador o una máquina virtual.", "Una macchina su cui girano i pod: un computer o una macchina virtuale.",
       "Une machine sur laquelle s'exécutent des pods : un ordinateur ou une machine virtuelle."),
     T("Knoten, Node, Worker, Server", "node, worker, server", "nodo, worker, servidor", "nodo, worker, server", "nœud, worker, serveur")),
    ("control_plane_node", "infrastructure", "control-plane.svg", "Control plane", T("Steuerungsebene", "Control plane", "Plano de control", "Piano di controllo", "Plan de contrôle"),
     T("Der Knoten der Steuerungsebene: API-Server, Scheduler und Controller.", "The control plane node: API server, scheduler and controllers.",
       "El nodo del plano de control: servidor API, scheduler y controladores.", "Il nodo del piano di controllo: server API, scheduler e controller.",
       "Le nœud du plan de contrôle : serveur API, ordonnanceur et contrôleurs."),
     T("Steuerungsebene, Master, Control Plane", "control plane, master", "plano de control, máster", "piano di controllo, master", "plan de contrôle, maître")),
    ("etcd", "infrastructure", "etcd.svg", "etcd", same("etcd"),
     T("Der Schlüssel-Wert-Speicher, in dem der Cluster seinen Zustand hält.", "The key-value store in which the cluster keeps its state.",
       "El almacén clave-valor donde el clúster guarda su estado.", "L'archivio chiave-valore in cui il cluster conserva il suo stato.",
       "Le magasin clé-valeur où le cluster conserve son état."),
     T("etcd, Datenbank, Zustand, Speicher", "etcd, database, state, store", "etcd, base de datos, estado, almacén", "etcd, database, stato, archivio", "etcd, base de données, état, stockage")),
]

# the components of the control plane and of the nodes: the labeled icon without its label, the
# component's name under it (the source icon, the description, keywords)
CONTROL = [
    ("kube_apiserver", "kube-apiserver", "api.svg",
     T("Die Schnittstelle der Steuerungsebene: nimmt alle Anfragen an den Cluster an.", "The front end of the control plane: takes every request to the cluster.",
       "La interfaz del plano de control: recibe todas las peticiones al clúster.", "L'interfaccia del piano di controllo: riceve tutte le richieste al cluster.",
       "L'interface du plan de contrôle : reçoit toutes les requêtes au cluster."),
     T("API-Server, api, Steuerungsebene", "API server, api, control plane", "servidor API, api, plano de control", "server API, api, piano di controllo", "serveur API, api, plan de contrôle")),
    ("kube_scheduler", "kube-scheduler", "sched.svg",
     T("Verteilt neue Pods auf die Knoten.", "Assigns new pods to nodes.", "Asigna los pods nuevos a los nodos.", "Assegna i nuovi pod ai nodi.", "Affecte les nouveaux pods aux nœuds."),
     T("Scheduler, sched, Steuerungsebene", "scheduler, sched, control plane", "scheduler, sched, plano de control", "scheduler, sched, piano di controllo", "ordonnanceur, sched, plan de contrôle")),
    ("kube_controller_manager", "kube-controller-manager", "c-m.svg",
     T("Führt die Controller aus, die den gewünschten Zustand herstellen.", "Runs the controllers that bring about the desired state.",
       "Ejecuta los controladores que establecen el estado deseado.", "Esegue i controller che producono lo stato desiderato.",
       "Exécute les contrôleurs qui établissent l'état souhaité."),
     T("Controller, c-m, Steuerungsebene", "controller, c-m, control plane", "controlador, c-m, plano de control", "controller, c-m, piano di controllo", "contrôleur, c-m, plan de contrôle")),
    ("cloud_controller_manager", "cloud-controller-manager", "c-c-m.svg",
     T("Verbindet den Cluster mit der Schnittstelle des Cloud-Anbieters.", "Links the cluster to the cloud provider's interface.",
       "Conecta el clúster con la interfaz del proveedor de la nube.", "Collega il cluster all'interfaccia del fornitore cloud.",
       "Relie le cluster à l'interface du fournisseur cloud."),
     T("Cloud, c-c-m, Steuerungsebene", "cloud, c-c-m, control plane", "nube, c-c-m, plano de control", "cloud, c-c-m, piano di controllo", "cloud, c-c-m, plan de contrôle")),
    ("kubelet", "kubelet", "kubelet.svg",
     T("Der Agent auf jedem Knoten, der die Pods startet und überwacht.", "The agent on every node that starts and watches the pods.",
       "El agente de cada nodo que inicia y vigila los pods.", "L'agente su ogni nodo che avvia e sorveglia i pod.",
       "L'agent de chaque nœud qui démarre et surveille les pods."),
     T("kubelet, Agent, Knoten", "kubelet, agent, node", "kubelet, agente, nodo", "kubelet, agente, nodo", "kubelet, agent, nœud")),
    ("kube_proxy", "kube-proxy", "k-proxy.svg",
     T("Setzt auf jedem Knoten die Netzwerkregeln für Services um.", "Applies the network rules for services on every node.",
       "Aplica en cada nodo las reglas de red de los servicios.", "Applica su ogni nodo le regole di rete dei servizi.",
       "Applique sur chaque nœud les règles réseau des services."),
     T("Proxy, k-proxy, Netzwerk, Knoten", "proxy, k-proxy, network, node", "proxy, k-proxy, red, nodo", "proxy, k-proxy, rete, nodo", "proxy, k-proxy, réseau, nœud")),
]

HELM = ("helm_chart", "helm-chart.svg", "Helm chart", T("Helm-Chart", "Helm chart", "Chart de Helm", "Chart Helm", "Chart Helm"),
        T("Ein Paket aus Vorlagen und Werten, mit dem Helm eine Anwendung im Cluster installiert.",
          "A package of templates and values with which Helm installs an application in the cluster.",
          "Un paquete de plantillas y valores con el que Helm instala una aplicación en el clúster.",
          "Un pacchetto di modelli e valori con cui Helm installa un'applicazione nel cluster.",
          "Un paquet de modèles et de valeurs avec lequel Helm installe une application dans le cluster."),
        T("Helm, Chart, Paket, Vorlage, Installation", "Helm, chart, package, template, installation", "Helm, chart, paquete, plantilla, instalación",
          "Helm, chart, pacchetto, modello, installazione", "Helm, chart, paquet, modèle, installation"))

# frames: containers (JD10) with their name at the top left; (file, NameU, dashed, names, prompts, keywords, text)
FRAMES = [
    ("cluster_frame", "Cluster frame", False, T("Cluster (Rahmen)", "Cluster (frame)", "Clúster (marco)", "Cluster (cornice)", "Cluster (cadre)"),
     T("Ein Rahmen um alles, was zu einem Kubernetes-Cluster gehört: legen Sie Knoten und Namespaces hinein, er wächst mit.",
       "A frame around everything that belongs to a Kubernetes cluster: drop nodes and namespaces into it and it grows with them.",
       "Un marco alrededor de todo lo que pertenece a un clúster de Kubernetes: coloque nodos y namespaces dentro y crece con ellos.",
       "Una cornice attorno a tutto ciò che appartiene a un cluster Kubernetes: rilascia nodi e namespace al suo interno e cresce con essi.",
       "Un cadre autour de tout ce qui appartient à un cluster Kubernetes : déposez-y des nœuds et des namespaces, il s'agrandit avec eux."),
     T("Cluster, Rahmen, Kubernetes, Container", "cluster, frame, Kubernetes, container", "clúster, marco, Kubernetes, contenedor", "cluster, cornice, Kubernetes, contenitore", "cluster, cadre, Kubernetes, conteneur"),
     T("Cluster", "Cluster", "Clúster", "Cluster", "Cluster")),
    ("namespace_frame", "Namespace frame", True, T("Namespace (Rahmen)", "Namespace (frame)", "Namespace (marco)", "Namespace (cornice)", "Namespace (cadre)"),
     T("Ein gestrichelter Rahmen um die Ressourcen eines Namespace: legen Sie Pods, Services und mehr hinein, er wächst mit.",
       "A dashed frame around the resources of a namespace: drop pods, services and more into it and it grows with them.",
       "Un marco discontinuo alrededor de los recursos de un namespace: coloque pods, servicios y más dentro y crece con ellos.",
       "Una cornice tratteggiata attorno alle risorse di un namespace: rilascia pod, servizi e altro al suo interno e cresce con essi.",
       "Un cadre en tirets autour des ressources d'un namespace : déposez-y pods, services et plus, il s'agrandit avec eux."),
     T("Namespace, Rahmen, Bereich, Container", "namespace, frame, area, container", "namespace, marco, área, contenedor", "namespace, cornice, area, contenitore", "namespace, cadre, zone, conteneur"),
     T("Namespace: default", "Namespace: default", "Namespace: default", "Namespace: default", "Namespace : default")),
    ("node_frame", "Node frame", False, T("Knoten (Rahmen)", "Node (frame)", "Nodo (marco)", "Nodo (cornice)", "Nœud (cadre)"),
     T("Ein Rahmen um die Pods auf einem Knoten: legen Sie Pods hinein, er wächst mit.",
       "A frame around the pods on a node: drop pods into it and it grows with them.",
       "Un marco alrededor de los pods de un nodo: coloque pods dentro y crece con ellos.",
       "Una cornice attorno ai pod di un nodo: rilascia i pod al suo interno e cresce con essi.",
       "Un cadre autour des pods d'un nœud : déposez-y des pods, il s'agrandit avec eux."),
     T("Knoten, Node, Rahmen, Worker, Container", "node, frame, worker, container", "nodo, marco, worker, contenedor", "nodo, cornice, worker, contenitore", "nœud, cadre, worker, conteneur"),
     T("Knoten", "Node", "Nodo", "Nodo", "Nœud")),
]

QUICK = 6


# ---------------------------------------------------------------- writing

def write(path, text):
    path.write_text(text, encoding="utf-8", newline="\n")


def icon_master(name_u, names, kind, desc, keywords, svg, origin):
    prompt = {l: f"{names[l]}: {kind[l]}. {desc[l]} {origin[l]}" for l in LANGS}
    kw = {l: f"{names[l]}, Kubernetes, k8s, {keywords[l]}" for l in LANGS}
    out = GEN + f"# {names['de']} (SH-E01, Kubernetes-Symbol); das SVG daneben: siehe k8s_common/manifest.txt.\n"
    out += f"master: {name_u}\n" + tr(names, "name") + tr(prompt, "prompt") + tr(kw, "keywords") + tr(names, "text")
    out += f"line_style: Connector\nsvg: {svg}\ninclude: ../k8s_common/icon.inc\n"
    return out


def frame_master(name_u, dashed, names, prompts, keywords, text):
    out = GEN + (f"# {names['de']} (SH-E01): ein Container (JD10) ohne Fläche, {'gestrichelt' if dashed else 'durchgezogen'}, in Variantenfarbe 1; der\n"
                 "# Name oben links (k8s_common/frame.inc).\n")
    out += f"master: {name_u}\n" + tr(names, "name") + tr(prompts, "prompt") + tr(keywords, "keywords") + tr(text, "text")
    out += "style: Connector\ninclude: ../k8s_common/frame.inc\n"
    out += f"\n[Shape]\nLinePattern = {2 if dashed else 1}\n"
    out += f'\n[User]\nmsvShapeCategories:  Value = "Kubernetes;{name_u.split()[0]}"\n'
    return out


ICON_INC = GEN + """# Kubernetes-Symbole (SH-E01): Größe, Text und Verbindungspunkte aller Symbole.  15 mm breit, die Höhe im
# Seitenverhältnis des Originals (viewBox 18,035 x 17,500), nur gleichmäßig skalierbar (LockAspect: die
# Symbole bleiben, wie die Kubernetes-Autoren sie zeichnen).  Der Name steht mittig unter dem Symbol; vier
# Verbindungspunkte auf den Seitenmitten, die Richtung ins Symbol.  Wie JD32s AWS-Symbole.
[Shape]
Width = 15 mm
Width.us = 0.6 in
Height = {h_mm} mm
Height.us = {h_in} in
LockAspect = 1
# kein Design ändert das Symbol: ein Design von Visio gab fremden Symbolen sonst einen Schatten (über die
# Formatvorlage, deshalb auch ShdwPattern 0; JD32s Gegenprobe); das Bauwerkzeug gibt beides an die Untershapes
# weiter
LockThemeEffects = 1
ShdwPattern = 0
# der Name in der Schrift der Verbinder-Liste: dunkel auf der Seite auch in Designs, die auf Shapes weiß
# schreiben (Kontrast); keine Pfeilspitzen
QuickStyleType = 3
QuickStyleFontMatrix = 100
QuickStyleFillMatrix = 100
QuickStyleLineMatrix = 100
BeginArrow = 0
EndArrow = 0
# breit genug für die langen Namen der Ressourcen (CustomResourceDefinition) ohne Umbruch im Wort
TxtWidth = 50 mm
TxtWidth.us = 2 in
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

FRAME_INC = GEN + """# Kubernetes-Rahmen (SH-E01): Cluster, Namespace, Knoten als Container (JD10) ohne Fläche, nur Linie
# (style Connector, QuickStyleType 3, Linie 2 der Verbinder-Liste in Variantenfarbe 1: auch in Designs ohne
# Shape-Linien sichtbar).  Der Name steht fett oben links, die Kopfzeile ist zugleich ein Teil "Heading" wie
# bei Visios Containern (die Innenseite unten), damit Visio beim Anpassen Platz für den Namen lässt.
[Shape]
Width = 120 mm
Width.us = 4.75 in
Height = 80 mm
Height.us = 3.25 in
ObjType = 4
QuickStyleType = 3
QuickStyleLineMatrix = 2
QuickStyleLineColor = 100
BeginArrow = 0
EndArrow = 0
TxtWidth = MAX(Width-User.Pad*2,0.04 in)
TxtHeight = User.JFD_HeadingSize
TxtPinX = Width*0.5
TxtPinY = Height-User.JFD_HeadingSize*0.5
TxtLocPinX = TxtWidth*0.5
TxtLocPinY = TxtHeight*0.5
VerticalAlign = 1

[User]
msvStructureType:                 Value = "Container"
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
JFD_HeadingSize:                  Value = GUARD(MAX(8 mm,TEXTHEIGHT(TheText,Width)))
                                  Value.us = GUARD(MAX(0.3 in,TEXTHEIGHT(TheText,Width)))
# der Abstand des Namens zum Rahmen
Pad:                              Value = 2 mm
                                  Value.us = 0.08 in

# der Rahmen
[Geometry]
NoFill = TRUE
MoveTo  X = 0; Y = 0
LineTo  X = Width; Y = 0
LineTo  X = Width; Y = Height
LineTo  X = 0; Y = Height
LineTo  X = Geometry1.X1; Y = Geometry1.Y1

[Connection]
Row  X = Width*0.5; Y = 0; DirX = 0; DirY = 1
Row  X = Width; Y = Height*0.5; DirX = -1; DirY = 0
Row  X = Width*0.5; Y = Height; DirX = 0; DirY = -1
Row  X = 0; Y = Height*0.5; DirX = 1; DirY = 0

[Character]
Row  Style = 1; Size = 10 pt

[Paragraph]
Row  HorzAlign = 0
"""

# the heading part: a master's own part, after its sections (an included file has sections only)
HEADING_PART = """
# die Kopfzeile als Teil wie bei Visios Containern (die Innenseite unten); er zeichnet nichts
[Part Heading]
style: Connector

[Shape]
Height = GUARD(Sheet.1!User.JFD_HeadingSize)
PinY = GUARD(Sheet.1!Height-Sheet.1!User.JFD_HeadingSize*0.5)
LockTextEdit = 1

[User]
msvStructureType:           Value = "Heading"
msvSDContainerHeadingEdge:  Value = "Bottom"
"""

CP_NOTICE = ("<!-- Modified by JFDiagrammer (make_kubernetes.py, JD34): this is {src} of the Kubernetes icon set\n"
             "     (github.com/kubernetes/community, icons/svg/control_plane_components/labeled/, commit a620d469,\n"
             "     The Kubernetes Authors, Apache-2.0) with its text label removed; the drawing is unchanged.\n"
             "     The control plane icons have no unlabeled form; the component's name is the shape's text. -->\n")

NOTICE = ("Kubernetes icons © The Kubernetes Authors, licensed under Apache-2.0 (https://www.apache.org/licenses/LICENSE-2.0), "
          "from " + SOURCE + ". The six component icons are shown without their short label; the Helm chart is an own "
          "drawing on the heptagon of the pod icon. Kubernetes and Helm are trademarks of The Linux Foundation.")


def main():
    args = sys.argv[1:]
    if len(args) != 1:
        print(__doc__)
        return 2
    src = Path(args[0])
    FOLDER.mkdir(exist_ok=True)
    for f in FOLDER.iterdir():
        f.unlink()
    for name in ("icon.inc", "frame.inc", "manifest.txt", "LICENSE-Apache-2.0.txt"):
        (COMMON / name).unlink(missing_ok=True)
    manifest = []

    def put(data, name, origin):
        (FOLDER / name).write_bytes(data)
        manifest.append(f"kubernetes/{name}  {hashlib.sha256(data).hexdigest()}  {origin}")

    files = {}
    # the originals, byte for byte
    for (stem, folder, svg, name_u, names, desc, kw) in ICONS:
        data = (src / folder / svg).read_bytes()
        origin = {"resources": "icons/svg/resources/unlabeled/", "infrastructure": "icons/svg/infrastructure_components/unlabeled/"}[folder] + svg
        put(data, svg, origin + " (unchanged)")
        kind = K_INFRA if folder == "infrastructure" else K_RES
        files[stem] = icon_master(name_u, names, kind, desc, kw, svg, ORIGINAL)
    # the control plane and node components: each labeled icon without its label
    for (stem, name_u, svg, desc, kw) in CONTROL:
        cp = (src / "control_plane" / svg).read_text(encoding="utf-8")
        stripped, n = re.subn(r"\s*<text\b.*?</text>", "", cp, flags=re.S)
        if n != 1:
            print(f"error: {svg} has {n} text elements, not one")
            return 1
        head, sep, rest = stripped.partition("?>")
        note = CP_NOTICE.format(src=svg)
        body = head + sep + "\n" + note + rest.lstrip("\n") if sep else note + stripped
        out_name = svg.replace(".svg", "-nolabel.svg")
        put(body.encode("utf-8"), out_name, f"icons/svg/control_plane_components/labeled/{svg} (modified: text label removed)")
        files[stem] = icon_master(name_u, same(name_u), K_CP, desc, kw, out_name, ORIGINAL_CP)
    # the Helm chart (own drawing)
    stem, svg, name_u, names, desc, kw = HELM
    put((COMMON / svg).read_bytes(), svg, "k8s_common/helm-chart.svg (own drawing; heptagon and ring from icons/svg/resources/unlabeled/pod.svg)")
    files[stem] = icon_master(name_u, names, same("Helm"), desc, kw, svg, OWN)
    for (stem, name_u, dashed, names, prompts, kw, text) in FRAMES:
        files[stem] = frame_master(name_u, dashed, names, prompts, kw, text) + HEADING_PART
    for stem, body in files.items():
        write(FOLDER / f"{stem}.master", body)
    order = [i[0] for i in ICONS[:QUICK]] + [f[0] for f in FRAMES] + [i[0] for i in ICONS[QUICK:]] + [c[0] for c in CONTROL] + [HELM[0]]
    assert sorted(order) == sorted(files), "every master once"
    st = GEN + ("# Kubernetes (SH-E01, JD34): die offiziellen Kubernetes-Symbole (Apache-2.0, k8s_common/README.md),\n"
                "# Rahmen für Cluster, Namespace und Knoten als Container, ein eigenes Helm-Chart.  Schnell-Shapes: die\n"
                "# ersten sechs Symbole.\n")
    st += "stencil: Kubernetes\nfile: kubernetes\n" + tr(same("Kubernetes"), "name")
    st += "category: software\n"
    st += "masters: " + ", ".join(order) + f"\nquick: {QUICK}\n"
    st += "notice: " + NOTICE + "\n"
    write(FOLDER / "stencil.txt", st)
    h = VB_H / VB_W * 15.0
    write(COMMON / "icon.inc", ICON_INC.replace("{h_mm}", f"{h:.3f}").replace("{h_in}", f"{h / 25.4:.4f}"))
    write(COMMON / "frame.inc", FRAME_INC)
    lic = (src / "LICENSE").read_bytes()
    (COMMON / "LICENSE-Apache-2.0.txt").write_bytes(lic)
    manifest.append(f"k8s_common/LICENSE-Apache-2.0.txt  {hashlib.sha256(lic).hexdigest()}  LICENSE (unchanged)")
    manifest.sort()
    write(COMMON / "manifest.txt", f"# Erzeugt von stencils/make_kubernetes.py (JD34).\n# Source: {SOURCE}\n# file  sha256  origin\n" + "\n".join(manifest) + "\n")
    print(f"{len(files)} masters, {len(manifest)} files")
    return 0


if __name__ == "__main__":
    sys.exit(main())
