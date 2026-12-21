# Support plateforme

Les statuts sont basés uniquement sur les tests réellement exécutés.

| Fonctionnalité | Implémentée | Testée | Linux | Windows | macOS |
|---|---|---|---|---|---|
| Workspace / CLI | PARTIAL | VERIFIED | NOT TESTED | VERIFIED | NOT TESTED |
| Inventaire d'interfaces et sous-réseaux | IMPLEMENTED | VERIFIED | NOT TESTED | VERIFIED | NOT TESTED |
| TCP Connect loopback | IMPLEMENTED | VERIFIED | NOT TESTED | VERIFIED | NOT TESTED |
| SQLite: sessions et ports sélectionnés/observés | PARTIAL | TESTED | NOT TESTED | VERIFIED | NOT TESTED |
| Exports de rapports JSON, HTML et TXT | PARTIAL | TESTED | NOT TESTED | VERIFIED | NOT TESTED |
| Builds et tests natifs de distribution npm | CONFIGURED | NOT RUN | NOT TESTED | NOT TESTED | NOT TESTED |
| Découverte active du LAN | NOT IMPLEMENTED | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED |
| UDP | NOT IMPLEMENTED | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED |
| SYN/ACK/FIN/NULL/Xmas | NOT IMPLEMENTED | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED |
| Détection de services | NOT IMPLEMENTED | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED |
| Empreinte OS | NOT IMPLEMENTED | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED |
| Évaluation de vulnérabilités | NOT IMPLEMENTED | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED |
| TUI | NOT IMPLEMENTED | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED |
| NVIDIA | NOT IMPLEMENTED | NOT TESTED | NOT TESTED | NOT TESTED | NOT TESTED |

`network-interface` rapporte le nom, l'index, l'adresse MAC si disponible, les
adresses IP et les sous-réseaux déduits des masques système. Les états
opérationnels (UP/DOWN) ne sont pas fournis par cette interface et ne sont donc
pas annoncés. Les sondes TCP sont techniquement implémentées uniquement pour
`127.0.0.0/8` et `::1`; l'API du moteur rejette toute autre adresse.

Les tests SQLite et rapports ont été exécutés sous Windows. Les implémentations
utilisent des interfaces portables, mais aucun test Linux/macOS n'a été exécuté;
la compilation seule ne sera pas considérée comme validation de ces plateformes.

Le workflow `.github/workflows/ci.yml` configure les mêmes vérifications sur
Ubuntu, Windows et macOS. `.github/workflows/release.yml` ajoute des builds et
tests natifs pour Windows x64/ARM64, Linux x64/ARM64 et macOS x64/ARM64.
Tant qu'un run distant réussi n'a pas été constaté, les binaires de
distribution ne sont pas déclarés supportés et Linux/macOS restent indiqués
comme non testés.

Le package npm n'est ni publié ni installé depuis une release publique. La
première release GitHub est créée en brouillon après réussite des builds; sa
publication et celle du package npm nécessitent des actions manuelles.

