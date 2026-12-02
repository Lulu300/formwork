---
title: Globex lists
---

Tight bullets:

- one
- two
- three

Loose bullets:

- one

- two

- three

Star and plus markers:

* star one
* star two

+ plus one
+ plus two

Ordered from 1:

1. first
2. second
3. third

Ordered with an odd start and a parenthesis:

7) seventh
8) eighth

Ordered from zero:

0. zero
1. one

Ordered with a big start:

123456789. big

All items numbered 1:

1. one
1. two
1. three

Six levels of nesting:

- level 1
  - level 2
    - level 3
      - level 4
        - level 5
          - level 6

Nine levels of ordered nesting:

1. a
   1. b
      1. c
         1. d
            1. e
               1. f
                  1. g
                     1. h
                        1. i

Mixed nesting:

1. ordered
   - bullet inside
     1. ordered again
        - bullet again
2. back to ordered

An item with several paragraphs:

- First paragraph of the item.

  Second paragraph of the same item.

- Next item.

An item with code:

1. Run this:

   ```sh
   formwork convert acme.md
   ```

2. Then this:

       indented code inside an item

Two adjacent lists split by a comment:

- list A item

<!-- -->

- list B item

Different markers make two lists:

- dash
+ plus
* star

An empty item:

-
- not empty

A list right after a paragraph:
- this interrupts the paragraph
- as GFM allows

A numbered list right after a paragraph:
2. does not interrupt it

Long item text that wraps over many words to test the indentation of the continuation lines in Word, with French words like « été » and numbers 1 234,56.
