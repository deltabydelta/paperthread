# The page in the Chrome Web Store

Everything that the store asks for, ready to copy.

## Store listing

**Name:** Import to Paperthread

**Summary** (from the manifest): Puts the PDF you are looking at into Paperthread, in a new project or one that you have.

**Description:**

Open a PDF in your browser, press the button, choose a project, and the PDF is in Paperthread.

The button asks one question: should the paper go into a project that you have, or into a new one? Paperthread reads the title from the first page of the PDF, and you can type another one before it goes in.

It works where you are logged in, for example through your library. On many article pages the button finds the PDF without opening it first. When a page has several PDFs, you pick one.

This button needs Paperthread, a free and open program for the Mac (Apple silicon, version 0.9.0 or later). There you say in your own words what you took from a paper, and every point is checked against the paper itself. Get it at https://github.com/deltabydelta/paperthread and open it once, so that your browser learns where it is.

The button looks at a page only when you press it. The PDF goes to Paperthread on your own computer and to no other place. There is no account, no server and no advertising. The code is open: https://github.com/deltabydelta/paperthread/tree/main/extension

**Category:** Tools, or the one for education or work if the store offers a better one.

**Language:** English

**Pictures:** `icon` is in the package. `docs/store/1.png` to `3.png` (1280 by 800) and `docs/store/tile.png` (440 by 280).

**Home page:** https://github.com/deltabydelta/paperthread

**Support:** https://github.com/deltabydelta/paperthread/issues

## Privacy

**Single purpose:** Import the PDF of the page in front of the reader into the program Paperthread on the same computer.

**activeTab:** The button has to find the PDF of the page that the reader is looking at. It gets the right to that one page when the reader presses it, and to no other page.

**scripting:** A few lines run in that page after the press. They read its title and the addresses of its PDFs, and they fetch the PDF with the reader's own login on that site.

**nativeMessaging:** The extension hands the PDF to the program Paperthread, which the reader has installed, and asks it for the names of the reader's projects. This is the only place that the PDF goes to.

**Remote code:** No. All code is in the package.

**Data:** Tick "Website content", because the PDF and the title of the page are handed to the program on the same computer, and "Web history" if the form counts the address of that one page as such. Tick nothing else. All three statements below the list are true: nothing is sold, nothing is used for another purpose, nothing is used to judge whether somebody gets a loan.

**Privacy policy:** https://github.com/deltabydelta/paperthread/blob/main/docs/extension-privacy.md

## Test instructions

The extension hands PDFs to a free program for the Mac. To test it:

1. On a Mac with Apple silicon run `brew install --cask deltabydelta/tap/paperthread`, or download https://github.com/deltabydelta/paperthread/releases/latest/download/Paperthread.dmg
2. Open Paperthread once. The program has no paid Apple signature, so macOS asks for System Settings, Privacy & Security, "Open Anyway". No account is needed.
3. Open the PDF https://arxiv.org/pdf/1706.03762 in Chrome and press the button.
4. Choose "A new project", type a name and press "Import". Then press "Open in Paperthread".

Without the program, the button says that Paperthread was not found and where to get it.
