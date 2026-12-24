# Nouveautés

<!--
The short "what's new" the app shows after an update, in French (SPEC §14, Updates). The
full CHANGELOG.md stays the reference, in English only, on the GitHub release page.

- One section per release, newest first: `## <version>`, then at most five short lines,
  each starting with `- `. Other lines are left out.
- Write for the people who use the app: what they see, what they can now do, what works
  better. Never crates, CI, APIs, file formats or warning IDs.
- Every app language has its own file in this folder, with the same versions.
- The release package writes the section of its version in every file (docs/RELEASE.md
  §1). Until then the section holds the line `- TODO`, which `npx vitest run` refuses once
  the app has that version.
-->

## 4.15.1

- Au moment de convertir, un nom de fichier dont l'extension ne correspond pas au format choisi est signalé tout de suite.
- Au retour en Markdown, Formwork prévient maintenant aussi quand une seule colonne a été élargie dans Word, et avertit moins souvent pour rien après un fractionnement ou une fusion de cellules.
- Un document Word ne peut plus être remplacé par son propre fichier de relecture.

## 4.15.0

- L'assistant IA ne garde plus de mémoire d'une conversion à l'autre, et l'application en libère davantage après « Vérifier ».
- Convertir un document qui contient des images sollicite beaucoup moins le processeur.
- Au retour en Markdown, Formwork prévient quand une image redimensionnée ou recadrée dans Word, ou une colonne élargie, ne peut pas garder ce réglage.
- Un fichier abîmé ou démesuré ne fait plus planter la conversion : ce qui est perdu est signalé.
- Sous Windows, remplacer un fichier qu'un autre programme est en train de lire ne donne plus l'erreur « lecture seule ».

## 4.14.0

- L'application, la ligne de commande et l'assistant IA savent maintenant faire les mêmes choses : ce que l'un propose, les autres le proposent aussi.
- Un bouton « Nouvelle version » écrit la version suivante avec une note et un auteur, et un petit bouton permet de modifier tout l'historique des versions.
- Sur l'écran de travail, réglez les options d'une seule conversion : moteur PDF, formules, diagrammes, mise en page, typographie et nom du fichier.
- Vérifiez un modèle Word quand vous voulez, ou examinez-le avant de créer un profil ; les champs peuvent être réordonnés et partager une valeur.
- Un fichier Word enregistré par un autre programme, comme Google Docs, redonne maintenant ses champs en Markdown.

## 4.13.0

- La conversion est plus rapide et consomme moins de mémoire, dans l'application comme en ligne de commande.
- L'application est plus légère : la liste des profils, la galerie de thèmes et les pages déjà vues s'affichent plus vite.
- L'assistant IA reste réactif pendant un export long, peut l'annuler et libère sa mémoire au repos.
- Un fichier que Formwork réécrit garde ses étiquettes du Finder, ses permissions et ses liens.
- Les dossiers épinglés affichent des compteurs à jour et leur dernière conversion.

## 4.12.0

- Les champs du formulaire montrent leur valeur par défaut ; un champ peut être une liste à un ou plusieurs choix, prendre plusieurs valeurs, ou proposer un calendrier pour les dates.
- Un profil peut être supprimé directement depuis la liste.
- Les propriétés de document liées ne s'affichent que si elles fonctionnent, et disent pourquoi sinon.
- Les montants des tableaux sont alignés à droite, et une liste reste sur la même page que la phrase qui l'introduit.
- Chaque réglage de mise en page propose « Comme le modèle », la mise en forme des tableaux peut être intégrée au modèle, et Word peut remplir les numéros de page de la table des matières à l'ouverture du document (en option).

## 4.11.0

- Sous Windows, une application réduite ne retient plus vos dossiers, et une clé USB peut être éjectée.
- Les changements faits ailleurs s'affichent tout de suite, même pendant que l'application enregistre.
- Un modèle abîmé par SharePoint ou ONLYOFFICE a maintenant un bouton « Réparer ».
- Les PDF d'ONLYOFFICE montrent le bon texte dans les champs d'en-tête, et les nouvelles polices sont prises en compte sans délai (sous Linux, il suffit de Xvfb).
- La CLI et l'assistant IA (MCP) utilisent maintenant les mêmes dossiers de polices que l'application.

## 4.10.0

- L'application suit maintenant tout de suite les changements faits ailleurs : profils, aperçus, fichier Markdown ouvert et dossiers épinglés se mettent à jour sans redémarrage.
- ONLYOFFICE et Euro-Office peuvent maintenant produire le PDF, avec les bons numéros de page dans la table des matières et les polices nouvellement installées prises en compte. Ils se choisissent dans les Réglages.
- Les listes déroulantes se convertissent dans toutes les langues d'un profil, comme les cases à cocher le faisaient déjà.
- Les propriétés du document (société, responsable, auteur…) ont maintenant leurs propres champs, avec les valeurs du modèle par défaut.
- Les PDF faits avec LibreOffice affichent maintenant le bon texte dans les en-têtes qui montrent un champ, et sur Mac ils utilisent les polices du Mac.

## 4.9.0

- Les modèles dont le tableau des versions est prévu pour le bouton + de Word fonctionnent maintenant : Formwork remplit une ligne par entrée, et le bouton + ajoute toujours une ligne avec un sélecteur de date qui marche.
- Les dates françaises écrivent maintenant le premier du mois « 1er », comme Word en français.
- L'application consomme moins de mémoire, au repos comme après avoir parcouru ses écrans.
- Ouvrir Formwork sur un dossier vide n'affiche plus la fenêtre « mise à jour ».

## 4.8.0

- Une barre de progression montre maintenant le téléchargement et l'installation d'une mise à jour : on voit enfin que quelque chose se passe.
- Après une mise à jour, Formwork revient au premier plan et vous dit ce qui a changé, dans une petite fenêtre comme celle-ci.
- Le bandeau de mise à jour est plus net : son texte et ses boutons sont enfin alignés.
- Sous Linux, l'application installe maintenant ses mises à jour toute seule.
- Sous Linux, un nouveau format AppImage : un seul fichier, à lancer sans rien installer.
