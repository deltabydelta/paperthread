- `text` is one or two short plain sentences with one idea. Explain a technical word the first time.
- `quotes` need at least five words. Use `{"text": "...", "page": 9}` when the same words stand in two places. A
  sentence that runs into another column or page is two quotes.
- `outside: true` marks anything the paper does not say: background, your opinion or judgement, a link to the person's
  own work, your own calculation. A calculation also gets boxes or quotes, to show where its numbers come from. Split a
  point that mixes the paper's words with yours.
- `boxes` are for figures, tables and equations: left, top, right, bottom in points from the top left corner. The
  `label` starts with words printed on that page. Your own words may follow a comma.
- `replace` takes one note, without the list around it.

**For a box:** `picture` shows a page with one pixel for each point. Read off the corners. Then ask for the same page
with that box, which cuts it out at twice the size, and correct the corners until nothing is cut off. `find` gives the
box of a quote, which helps for a row in a table.
