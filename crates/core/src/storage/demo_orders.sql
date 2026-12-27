-- 演示订单数据库
-- 包含客户、产品、订单、订单明细四张表

-- 客户表
CREATE TABLE IF NOT EXISTS customers (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    email TEXT NOT NULL UNIQUE,
    phone TEXT,
    address TEXT,
    city TEXT,
    created_at DATETIME NOT NULL DEFAULT (datetime('now'))
);

-- 产品表
CREATE TABLE IF NOT EXISTS products (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    category TEXT NOT NULL CHECK (category IN ('Electronics', 'Office Supplies', 'Home')),
    price REAL NOT NULL CHECK (price > 0),
    stock INTEGER NOT NULL DEFAULT 0 CHECK (stock >= 0),
    description TEXT,
    created_at DATETIME NOT NULL DEFAULT (datetime('now'))
);

-- 订单表
CREATE TABLE IF NOT EXISTS orders (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    customer_id INTEGER NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('Awaiting payment', 'Paid', 'In transit', 'Completed', 'Canceled')),
    total_amount REAL NOT NULL DEFAULT 0,
    remark TEXT,
    created_at DATETIME NOT NULL DEFAULT (datetime('now')),
    updated_at DATETIME NOT NULL DEFAULT (datetime('now')),
    FOREIGN KEY (customer_id) REFERENCES customers(id)
);

-- 订单明细表
CREATE TABLE IF NOT EXISTS order_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    order_id INTEGER NOT NULL,
    product_id INTEGER NOT NULL,
    quantity INTEGER NOT NULL CHECK (quantity > 0),
    unit_price REAL NOT NULL CHECK (unit_price > 0),
    subtotal REAL GENERATED ALWAYS AS (quantity * unit_price) STORED,
    FOREIGN KEY (order_id) REFERENCES orders(id),
    FOREIGN KEY (product_id) REFERENCES products(id)
);

-- 索引
CREATE INDEX IF NOT EXISTS idx_orders_customer ON orders(customer_id);
CREATE INDEX IF NOT EXISTS idx_orders_status ON orders(status);
CREATE INDEX IF NOT EXISTS idx_order_items_order ON order_items(order_id);
CREATE INDEX IF NOT EXISTS idx_order_items_product ON order_items(product_id);
CREATE INDEX IF NOT EXISTS idx_products_category ON products(category);

-- ======== 示例数据 ========

-- 客户数据（10 条）
INSERT INTO customers (name, email, phone, address, city) VALUES
    ('Zhang Wei', 'zhangwei@example.com', '13800138001', '88 Jianguo Road, Chaoyang', 'Beijing'),
    ('Li Na', 'lina@example.com', '13900139002', '100 Lujiazui Ring Road, Pudong', 'Shanghai'),
    ('Wang Qiang', 'wangqiang@example.com', '13700137003', 'Huaxia Road, Zhujiang New Town, Tianhe', 'Guangzhou'),
    ('Liu Yang', 'liuyang@example.com', '13600136004', 'Technology Park South Road, Nanshan', 'Shenzhen'),
    ('Chen Jing', 'chenjing@example.com', '13500135005', 'Tianfu Avenue North, Wuhou', 'Chengdu'),
    ('Zhao Lei', 'zhaolei@example.com', '13400134006', 'Moling, Jiangning', 'Nanjing'),
    ('Sun Fang', 'sunfang@example.com', '13300133007', 'Wensan Road, Xihu', 'Hangzhou'),
    ('Zhou Ming', 'zhouming@example.com', '13200132008', 'Lugu, Yuelu', 'Changsha'),
    ('Wu Xiuying', 'wuxiuying@example.com', '13100131009', 'Tianfu Third Street, High-Tech Zone', 'Chengdu'),
    ('Zheng Tao', 'zhengtao@example.com', '13000130010', 'Zhongguancun South Avenue, Haidian', 'Beijing');

-- 产品数据（15 条，3 个类别）
INSERT INTO products (name, category, price, stock, description) VALUES
    ('K8 Pro Mechanical Keyboard', 'Electronics', 599.00, 120, '87 keys, dual-mode Bluetooth, red switches'),
    ('M720 Wireless Mouse', 'Electronics', 299.00, 200, 'Multi-device switching and 12-month battery life'),
    ('USB-C Dock', 'Electronics', 459.00, 80, '8-in-1 dock with 4K HDMI output'),
    ('27-inch 4K Monitor', 'Electronics', 2499.00, 35, 'IPS panel with 65 W USB-C charging'),
    ('WH-900 Noise-Canceling Headphones', 'Electronics', 1299.00, 60, 'Active noise cancellation and 30-hour battery life'),
    ('A4 Printer Paper (5 packs)', 'Office Supplies', 89.00, 500, '70 gsm bright white copy paper, 500 sheets per pack'),
    ('Gel Pen Set', 'Office Supplies', 25.00, 800, '12 black 0.5 mm gel pens'),
    ('Document Organizer', 'Office Supplies', 45.00, 300, 'Three-tier metal desk organizer'),
    ('Whiteboard (90 x 120 cm)', 'Office Supplies', 158.00, 50, 'Magnetic whiteboard with markers and magnets'),
    ('Sticky Note Set', 'Office Supplies', 18.00, 1000, '76 x 76 mm, 100 sheets in each of five colors'),
    ('Ergonomic Chair', 'Home', 1599.00, 40, 'Adjustable lumbar support and headrest with breathable mesh'),
    ('LED Desk Lamp', 'Home', 199.00, 150, 'Flicker-free with adjustable brightness and color temperature'),
    ('Humidifier', 'Home', 129.00, 100, 'Ultrasonic humidifier with a 4 L tank'),
    ('Desk Organizer', 'Home', 39.00, 400, 'Bamboo organizer with multiple compartments'),
    ('Insulated Coffee Mug Set', 'Home', 69.00, 250, '500 ml capacity with a 316 stainless steel liner');

-- 订单数据（20 条，5 种状态）
INSERT INTO orders (customer_id, status, total_amount, remark, created_at, updated_at) VALUES
    (1, 'Completed', 898.00, 'Please ship as soon as possible', '2025-01-15 10:30:00', '2025-01-18 14:00:00'),
    (2, 'Completed', 2499.00, NULL, '2025-01-20 09:15:00', '2025-01-25 16:30:00'),
    (1, 'Paid', 459.00, 'Invoice to XX Technology Co., Ltd.', '2025-02-01 11:00:00', '2025-02-01 11:05:00'),
    (3, 'In transit', 1897.00, NULL, '2025-02-05 14:20:00', '2025-02-07 09:00:00'),
    (4, 'Awaiting payment', 299.00, NULL, '2025-02-10 16:45:00', '2025-02-10 16:45:00'),
    (5, 'Completed', 357.00, 'Leave at reception', '2025-02-12 08:30:00', '2025-02-15 11:20:00'),
    (6, 'Canceled', 1599.00, 'No longer needed', '2025-02-14 13:00:00', '2025-02-14 15:30:00'),
    (2, 'In transit', 623.00, NULL, '2025-02-18 10:10:00', '2025-02-20 08:45:00'),
    (7, 'Paid', 2798.00, 'Weekend delivery', '2025-02-20 15:30:00', '2025-02-20 15:35:00'),
    (8, 'Completed', 132.00, NULL, '2025-02-22 09:45:00', '2025-02-25 10:00:00'),
    (3, 'Awaiting payment', 599.00, NULL, '2025-02-25 11:20:00', '2025-02-25 11:20:00'),
    (9, 'Completed', 2957.00, 'Business purchase', '2025-02-28 14:00:00', '2025-03-03 09:30:00'),
    (10, 'In transit', 757.00, NULL, '2025-03-01 10:00:00', '2025-03-03 14:00:00'),
    (4, 'Paid', 1299.00, 'Birthday gift', '2025-03-05 16:30:00', '2025-03-05 16:35:00'),
    (5, 'Completed', 89.00, NULL, '2025-03-08 08:00:00', '2025-03-10 12:00:00'),
    (1, 'Awaiting payment', 1798.00, NULL, '2025-03-10 11:30:00', '2025-03-10 11:30:00'),
    (6, 'Paid', 267.00, NULL, '2025-03-12 14:15:00', '2025-03-12 14:20:00'),
    (7, 'Completed', 199.00, NULL, '2025-03-15 09:00:00', '2025-03-18 15:00:00'),
    (8, 'In transit', 528.00, 'Handle with care', '2025-03-18 13:45:00', '2025-03-20 10:00:00'),
    (10, 'Canceled', 459.00, 'Duplicate order', '2025-03-20 10:30:00', '2025-03-20 14:00:00');

-- 订单明细数据（33 条）
INSERT INTO order_items (order_id, product_id, quantity, unit_price) VALUES
    -- 订单1: 键盘 + 鼠标
    (1, 1, 1, 599.00),
    (1, 2, 1, 299.00),
    -- 订单2: 显示器
    (2, 4, 1, 2499.00),
    -- 订单3: 扩展坞
    (3, 3, 1, 459.00),
    -- 订单4: 键盘 + 耳机
    (4, 1, 1, 599.00),
    (4, 5, 1, 1299.00),
    -- 订单5: 鼠标
    (5, 2, 1, 299.00),
    -- 订单6: 打印纸 + 中性笔 + 收纳架
    (6, 6, 2, 89.00),
    (6, 7, 3, 25.00),
    (6, 8, 2, 45.00),
    -- 订单7: 人体工学椅
    (7, 11, 1, 1599.00),
    -- 订单8: 扩展坞 + 台灯
    (8, 3, 1, 459.00),
    (8, 12, 1, 199.00),
    -- 订单9: 显示器 + 鼠标
    (9, 4, 1, 2499.00),
    (9, 2, 1, 299.00),
    -- 订单10: 加湿器 + 收纳盒
    (10, 13, 1, 129.00),
    -- 订单11: 键盘
    (11, 1, 1, 599.00),
    -- 订单12: 显示器 + 扩展坞
    (12, 4, 1, 2499.00),
    (12, 3, 1, 459.00),
    -- 订单13: 键盘 + 白板
    (13, 1, 1, 599.00),
    (13, 9, 1, 158.00),
    -- 订单14: 耳机
    (14, 5, 1, 1299.00),
    -- 订单15: 打印纸
    (15, 6, 1, 89.00),
    -- 订单16: 人体工学椅 + 台灯
    (16, 11, 1, 1599.00),
    (16, 12, 1, 199.00),
    -- 订单17: 中性笔 + 便利贴 + 文件架
    (17, 7, 5, 25.00),
    (17, 10, 4, 18.00),
    (17, 8, 2, 45.00),
    -- 订单18: 台灯
    (18, 12, 1, 199.00),
    -- 订单19: 咖啡杯 + 扩展坞
    (19, 15, 1, 69.00),
    (19, 3, 1, 459.00),
    -- 订单20: 扩展坞
    (20, 3, 1, 459.00);
