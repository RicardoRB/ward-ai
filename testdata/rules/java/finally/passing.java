class Cleanup {
    void inner(Runnable[] tasks) {
        try {
            tasks[0].run();
        } finally {
            for (Runnable task : tasks) {
                if (task == null) {
                    break;
                }
                continue;
            }
            switch (tasks.length) {
                case 1:
                    break;
                default:
                    break;
            }
            Runnable r = () -> {
                return;
            };
        }
    }

    void text(Runnable task) {
        try {
            task.run();
        } finally {
            // break;
            String s = "break; continue;";
        }
    }
}
