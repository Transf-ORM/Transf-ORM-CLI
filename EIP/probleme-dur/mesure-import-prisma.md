# Problème dur — mesure de l'import Prisma sur `test.prisma`

État au 01/12/2026, commit `dde3e33` (`dev`). Première confrontation des critères du problème dur à un vrai schéma, demandée aux RDV 2 et 3.

## Question

Quelle part d'un schéma Prisma réaliste l'importeur fait-elle passer dans le pivot **sans perte**, et que resterait-il à reprendre à la main ?

Critères envisagés (RDV 2) : préservation ≥ 95 %, validité 100 %, 0 % de perte silencieuse. Le mentor a jugé 97 % « très bien » (RDV 3), en demandant ce que coûte le reste à corriger à la main et comment guider l'utilisateur.

## Méthode

- **Entrée** : `test.prisma` (271 lignes), le schéma de référence du dépôt. Il couvre l'essentiel de PSL sur PostgreSQL : multi-schéma, 3 enums, 11 modèles, 1 vue, alias de type, `@db.*`, `@map` / `@@map`, index triés et typés, `@@fulltext`, clé primaire composite, relations 1-1, 1-N, N-M implicite, auto-relation et relations nommées, `@ignore` / `@@ignore`, `Unsupported`, `dbgenerated`.
- **Commande** : `transf-orm convert --from prisma test.prisma` (build release).
- **Unité de mesure** : un **élément d'information** du schéma source (un modèle, une colonne, un attribut `@map`, `@db.*`, `@default`, `@unique`, un index, une clé étrangère, le type d'une relation, un commentaire de documentation…). Chaque élément est cherché dans le pivot JSON et classé :

  | Classe | Signification |
  |---|---|
  | ✅ Préservé | présent dans le pivot, exact |
  | 🟡 Approximé | l'information est dans le pivot, mais sous une forme imprécise ou contradictoire qu'un exportateur devra interpréter |
  | ❌ Perdu | absent du pivot, sans avertissement |
  | ⛔ Faux | présent mais incorrect |

- **Hors périmètre** : l'URL de connexion (`url = env(...)`, configuration et non schéma) et les commentaires `//` (non documentaires).
- **Limite** : tous les éléments ont le même poids (un `@map` compte autant qu'une relation). Le tableau par catégorie ci-dessous permet de pondérer autrement.

## Résultat

**Validité : 100 %** (sortie JSON valide, code 0, aucun crash). Avec #231, un schéma accepté par la grammaire ne peut plus faire planter l'importeur (#210).

| | Éléments | Part |
|---|---:|---:|
| ✅ Préservé | 318 | **89,6 %** |
| 🟡 Approximé | 12 | 3,4 % |
| ❌ Perdu | 15 | 4,2 % |
| ⛔ Faux | 10 | 2,8 % |
| **Total** | **355** | |

- **Préservation stricte : 89,6 %**, sous le seuil de 95 %.
- **Information présente (✅ + 🟡) : 93,0 %**.
- **Perte silencieuse (❌ + ⛔) : 7,0 %**, loin du 0 % visé.

### Après la correction des relations (#238)

#238 corrige le type des relations (#233). Même schéma, même méthode : exactement les 10 relations fausses passent à `oneToMany`, rien d'autre ne change dans le pivot.

| | Avant (`dde3e33`) | Après #238 |
|---|---:|---:|
| ✅ Préservé | 318 (89,6 %) | **328 (92,4 %)** |
| 🟡 Approximé | 12 (3,4 %) | 12 (3,4 %) |
| ❌ Perdu | 15 (4,2 %) | 15 (4,2 %) |
| ⛔ Faux | 10 (2,8 %) | **0** |
| Information présente (✅ + 🟡) | 93,0 % | **95,8 %** |
| Perte silencieuse (❌ + ⛔) | 7,0 % | **4,2 %** |

Il n'y a plus d'information fausse dans le pivot ; il reste des pertes et des approximations, suivies par #234 à #237.

### Détail par catégorie (avant #238)

| Catégorie | ✅ | 🟡 | ❌ | ⛔ | Commentaire |
|---|---:|---:|---:|---:|---|
| Datasource (`provider`, `schemas`) | 1 | 1 | | | la liste `schemas` n'est pas reportée dans `dbSchemas` (déductible des tables) |
| Generator (`provider`, `previewFeatures`) | | | 1 | | nécessaire pour régénérer un schéma Prisma |
| Alias de type `UuidPk` | | 1 | | | inliné correctement, mais le nom de l'alias disparaît |
| Commentaires `///` | | | 6 | | le pivot n'a pas de champ de documentation |
| Enums (3 enums, 11 valeurs, `@map`, `@@map`, `@@schema`) | 21 | | | | |
| Modèles (12, `@@map`, `@@schema`, `@@ignore`) | 37 | | | | `@@ignore` gardé en métadonnée récupérable |
| Colonnes (nom, type, nullabilité, tableau) | 85 | | | | |
| `@map` de colonne | 37 | | | | |
| `@db.*` | 40 | 10 | | | voir ci-dessous |
| `@default` | 30 | | | | `uuid()`, `now()`, `autoincrement()`, `dbgenerated` (brut), littéraux |
| `@id`, `@@id`, `@id(map:)` | 13 | | | | |
| `@unique`, `@updatedAt`, `@ignore` | 13 | | | | `@ignore` gardé en métadonnée récupérable |
| Index (`@@index`, `@@fulltext`, `@@unique`) | 13 | | 1 | | le nom SQL `map: "idx_users_created_at"` est perdu |
| Clés étrangères et noms de relation | 14 | | | | colonnes, références, `onDelete` |
| Type des relations | 2 | | | 10 | voir ci-dessous |
| Vue `UserStats` | 12 | | 7 | | types, `@unique` et `@db.Uuid` des colonnes perdus |

### Les trois problèmes qui pèsent le plus

1. **⛔ Type des relations faux (10 relations sur 12).** Pour une relation 1-N, le côté « un » (`User.posts Post[]`) est marqué `oneToOne` au lieu de `oneToMany`, et l'auto-relation `Comment.replies` n'a qu'un seul côté, lui aussi `oneToOne`. Seules la relation 1-1 `User`–`Profile` et la N-M implicite `Post`–`Tag` sont justes. Cause : pour choisir le type, `resolver.rs` cherche le champ retour dans le modèle **propriétaire de la clé étrangère** au lieu du modèle cible, et y trouve le champ scalaire de la relation. C'est un **bug corrigeable**, pas une limite du pivot : les clés étrangères, elles, sont toutes justes.
2. **❌ Vues sans types.** `ViewColumn` n'a que `name` et `dbName` : le type, la nullabilité et les attributs des colonnes d'une vue sont perdus. C'est une **limite du pivot** : il faut lui ajouter un `ColumnType` (montée de `pivot_version`).
3. **🟡 `@db.*` contradictoires (10).** L'information est gardée dans `dbHint`, mais le type scalaire la contredit : `@db.Date` donne un scalaire `timestamp(3)`, `@db.Timestamptz` un `timestamp` sans fuseau, `@db.Timestamp(0)` un `timestamp(3)`, `@db.Decimal(12, 2)` un `decimal(65, 30)`, et `@db.JsonB` un `json` avec un hint `custom("JsonB")` au lieu du scalaire `JsonB` prévu par le pivot. Un exportateur qui lit le scalaire produira un mauvais type.

Les autres pertes : le nom SQL des index (`map:` n'est pas lu, seul `name:` l'est), les commentaires `///`, le bloc `generator`, la liste `schemas`.

## Ce que coûtent les ~10 % restants

**Presque tout est corrigeable dans l'outil, pas à la main.** Sur les 37 éléments non préservés :

| Origine | Éléments | Correction |
|---|---:|---|
| Bug de l'importeur | 22 | type des relations (10, corrigé par #238), `@db.*` → scalaire (10, #235), nom d'index `map:` (1, #234), liste `schemas` (1, #237) |
| Limite du pivot | 13 | types des colonnes de vue (7, #236), commentaires de documentation (6, #237) |
| Spécifique à Prisma | 2 | bloc `generator` et alias → métadonnées récupérables (`unknownFeatures`, #237) |

Une fois ces corrections faites, `test.prisma` passerait à **100 % préservé** (sur ce schéma), critère « 0 % de perte silencieuse » compris.

Le vrai travail manuel n'est donc pas dans l'import, mais dans **l'export vers un ORM qui n'a pas d'équivalent**. Pour `test.prisma` vers Drizzle, les éléments sont tous dans le pivot mais demanderont une décision :

| Élément | Pourquoi | Guidage possible |
|---|---|---|
| `Unsupported("hstore")` | pas de type Drizzle | proposer `customType` avec le SQL brut |
| `@default(dbgenerated("gen_random_uuid()"))` | SQL brut | reporter tel quel en `sql\`...\``, signaler |
| `@@fulltext` (×2) | pas d'index plein texte déclaratif sur PostgreSQL | proposer un index GIN sur `to_tsvector(...)` |
| `@ignore` / `@@ignore` | pas d'équivalent Drizzle | exclure du schéma et lister dans le rapport |

Soit **6 éléments sur 355 (1,7 %)**, chacun de l'ordre de quelques minutes à trancher. C'est la réponse à la question du mentor : la charge manuelle est faible **si l'outil produit un rapport** qui liste chaque élément, sa ligne dans le schéma source (les diagnostics de #216 savent déjà pointer une ligne ; le pivot devra garder cette position), la solution proposée et ce qui serait perdu sans intervention.

## Critères proposés

| Critère | Seuil | `dde3e33` | Après #238 |
|---|---|---|---|
| Préservation (✅) sur un schéma de référence | ≥ 97 % | 89,6 % | 92,4 % |
| Validité : sortie exploitable ou erreur localisée | 100 %, **jamais de crash** | 100 % (avec #231) | 100 % (avec #231) |
| Perte silencieuse (❌ + ⛔) | 0 % : toute perte est signalée | 7,0 % | 4,2 % |
| Éléments à décision manuelle à l'export | tous listés dans un rapport, avec une proposition | pas de rapport | pas de rapport |

## Prochaines étapes

1. ~~Corriger le type des relations~~ : fait dans #238 (#233).
2. Lire `map:` sur les index (#234), aligner les scalaires sur `@db.*` (#235), remplir `dbSchemas` (#237).
3. Ajouter un `ColumnType` aux colonnes de vue (#236) et un champ de documentation au pivot (#237) (nouvelle `pivot_version`).
4. Garder `generator` et les alias en `unknownFeatures` (#237).
5. Automatiser cette mesure : un test qui compare `test.prisma` à un inventaire attendu, pour suivre le taux à chaque PR.
6. Refaire la mesure sur 2 ou 3 schémas Prisma publics de projets réels, pour ne pas optimiser sur un seul fichier.
