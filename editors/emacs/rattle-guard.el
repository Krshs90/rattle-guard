;;; rattle-guard.el --- Check Rattle contracts while you write -*- lexical-binding: t; -*-

;; Author: Krshs90
;; URL: https://github.com/ProofGap/rattle-guard
;; Version: 0.15.1
;; Package-Requires: ((emacs "29.1"))
;; Keywords: languages, tools
;; SPDX-License-Identifier: MIT

;;; Commentary:

;; Shows findings about Rattle contracts through Eglot, and which answers each
;; contract lets its function return.  `rattle-guard-scan' checks the whole
;; project and lists what it finds in a buffer whose lines lead to the code.
;;
;; It needs the program `rattle-guard':
;; https://github.com/ProofGap/rattle-guard#install

;;; Code:

(require 'compile)
(require 'project)

(defgroup rattle-guard nil
  "Check Rattle contracts."
  :group 'tools
  :link '(url-link "https://proofgap.github.io/rattle-guard/"))

(defcustom rattle-guard-program "rattle-guard"
  "The program, or its full path if it isn't on the variable `exec-path'."
  :type 'string
  ;; A project must not pick what is run.
  :risky t)

(defcustom rattle-guard-minimum-severity "medium"
  "The least severe finding to show while you write."
  :type '(choice (const "info") (const "low") (const "medium") (const "high") (const "critical")))

(defvar rattle-guard-mode-syntax-table
  (let ((table (make-syntax-table)))
    (modify-syntax-entry ?/ ". 124b" table)
    (modify-syntax-entry ?* ". 23n" table)
    (modify-syntax-entry ?\n "> b" table)
    (modify-syntax-entry ?_ "_" table)
    (modify-syntax-entry ?' "." table)
    table)
  "Syntax table of `rattle-guard-rattle-mode'.")

(defconst rattle-guard--keywords
  `((,(regexp-opt '("requires" "ensures" "panics_only_if" "total_if" "always" "canceled" "spec" "ghost") 'symbols)
     . font-lock-builtin-face)
    (,(regexp-opt '("as" "async" "await" "break" "const" "continue" "crate" "dyn" "else" "enum" "extern" "fn" "for"
                    "if" "impl" "in" "let" "loop" "match" "mod" "move" "mut" "pub" "ref" "return" "safe" "self"
                    "static" "struct" "super" "trait" "type" "unsafe" "use" "where" "while")
                  'symbols)
     . font-lock-keyword-face)
    ("\\_<fn\\s-+\\(\\(?:\\sw\\|\\s_\\)+\\)" 1 font-lock-function-name-face)
    ("#!?\\[[^]\n]*\\]" . font-lock-preprocessor-face))
  "What `rattle-guard-rattle-mode' highlights.")

;;;###autoload
(define-derived-mode rattle-guard-rattle-mode prog-mode "Rattle"
  "A plain mode for Rattle code, for those who have no other."
  (setq-local comment-start "// "
              comment-start-skip "//+[/!]*\\s-*"
              font-lock-defaults '(rattle-guard--keywords)))

;;;###autoload
(add-to-list 'auto-mode-alist '("\\.rt\\'" . rattle-guard-rattle-mode))

(defvar eglot-server-programs)
(declare-function eglot-ensure "eglot")

(defun rattle-guard--server (&rest _)
  "The language server, with its settings."
  (list rattle-guard-program "lsp" :initializationOptions
        (list :minimumSeverity rattle-guard-minimum-severity)))

;;;###autoload
(defun rattle-guard-setup ()
  "Start the language server in each Rattle buffer from now on."
  (with-eval-after-load 'eglot
    (add-to-list 'eglot-server-programs
                 (cons 'rattle-guard-rattle-mode #'rattle-guard--server)))
  (add-hook 'rattle-guard-rattle-mode-hook #'eglot-ensure))

(define-compilation-mode rattle-guard-output-mode "Rattle Guard"
  "The findings of a whole project."
  (setq-local compilation-error-regexp-alist '(rattle-guard)
              compilation-error-regexp-alist-alist
              '((rattle-guard
                 "^\\(.+?\\):\\([0-9]+\\):\\([0-9]+\\): \\(?:critical\\|high\\|\\(medium\\)\\|\\(low\\|info\\)\\): "
                 1 2 3 (4 . 5)))))

(defun rattle-guard--run (&rest args)
  "Run the program with ARGS in this project, and show what it prints."
  (let* (;; In full, since a shell on Windows looks in the project first.
         (program (or (executable-find rattle-guard-program)
                      (user-error "Can't find the program %s" rattle-guard-program)))
         (project (project-current))
         (default-directory (if project (project-root project) default-directory)))
    (compilation-start
     (mapconcat #'shell-quote-argument (cons program args) " ")
     #'rattle-guard-output-mode
     (lambda (_) "*rattle-guard*"))))

;;;###autoload
(defun rattle-guard-scan (&optional base)
  "Check the contracts of this project.
With a prefix argument, ask for BASE, and only list what is new since then."
  (interactive (list (and current-prefix-arg (read-string "Compare with: " "main"))))
  (apply #'rattle-guard--run "scan" "." "--format" "short"
         (and base (list "--diff" base "--new-only"))))

;;;###autoload
(defun rattle-guard-strength ()
  "Show how much of what is wrong each contract of this project refuses."
  (interactive)
  (rattle-guard--run "strength" "." "--no-color"))

;;;###autoload
(defun rattle-guard-fix ()
  "Show a patch that writes stronger contracts, without any change."
  (interactive)
  (rattle-guard--run "fix" "." "--contracts" "--no-color"))

(provide 'rattle-guard)
;;; rattle-guard.el ends here
